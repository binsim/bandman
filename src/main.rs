#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    use axum::Router;
    use bandman::app::{App, shell};
    use bandman::db::connect_and_migrate;
    use bandman::state::AppState;
    use leptos::logging::log;
    use leptos::prelude::*;
    use leptos_axum::{LeptosRoutes, generate_route_list};

    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let conf = get_configuration(None).unwrap();
    let addr = conf.leptos_options.site_addr;
    let leptos_options = conf.leptos_options;

    let pool = connect_and_migrate()
        .await
        .expect("failed to connect to database or run migrations");
    tokio::task::spawn_blocking(bandman::auth::warm_password_hasher)
        .await
        .expect("password hasher failed to start");
    if let Err(error) = bandman::auth::bootstrap_admin(&pool).await {
        panic!("Admin bootstrap failed: {error}");
    }

    let state = AppState {
        leptos_options: leptos_options.clone(),
        pool: pool.clone(),
    };

    let routes = generate_route_list(App);

    let app = Router::new()
        .leptos_routes(&state, routes, {
            let leptos_options = leptos_options.clone();
            move || shell(leptos_options.clone())
        })
        .fallback(leptos_axum::file_and_error_handler::<AppState, _>(shell))
        .layer(tower_http::set_header::SetResponseHeaderLayer::overriding(
            axum::http::header::X_FRAME_OPTIONS,
            axum::http::HeaderValue::from_static("DENY"),
        ))
        .layer(tower_http::set_header::SetResponseHeaderLayer::overriding(
            axum::http::header::CONTENT_SECURITY_POLICY,
            axum::http::HeaderValue::from_static("frame-ancestors 'none'"),
        ))
        .layer(tower_http::set_header::SetResponseHeaderLayer::overriding(
            axum::http::header::X_CONTENT_TYPE_OPTIONS,
            axum::http::HeaderValue::from_static("nosniff"),
        ))
        .layer(tower_http::set_header::SetResponseHeaderLayer::overriding(
            axum::http::header::REFERRER_POLICY,
            axum::http::HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(axum::middleware::from_fn(security_headers))
        .layer(axum::middleware::from_fn(client_auth_status))
        .with_state(state);

    log!("listening on http://{}", &addr);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app.into_make_service())
        .await
        .unwrap();
}

#[cfg(feature = "ssr")]
async fn security_headers(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let setup = request.uri().path().starts_with("/setup");
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    if setup {
        headers.insert(
            axum::http::header::REFERRER_POLICY,
            axum::http::HeaderValue::from_static("no-referrer"),
        );
        headers.insert(
            axum::http::header::CACHE_CONTROL,
            axum::http::HeaderValue::from_static("no-store"),
        );
    }
    if bandman::auth::cookie_is_secure() {
        headers.insert(
            axum::http::header::STRICT_TRANSPORT_SECURITY,
            axum::http::HeaderValue::from_static("max-age=31536000"),
        );
    }
    response
}

/// Leptos reports every server-function failure as 500. Known auth failures are client errors.
#[cfg(feature = "ssr")]
async fn client_auth_status(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let response = next.run(request).await;
    if response.status() != axum::http::StatusCode::INTERNAL_SERVER_ERROR {
        return response;
    }

    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, 65_536).await else {
        return axum::response::Response::from_parts(parts, axum::body::Body::empty());
    };
    if let Some(status) = client_status_for_auth_body(&bytes) {
        parts.status = status;
    }
    axum::response::Response::from_parts(parts, axum::body::Body::from(bytes))
}

#[cfg(feature = "ssr")]
fn client_status_for_auth_body(body: &[u8]) -> Option<axum::http::StatusCode> {
    let Ok(text) = std::str::from_utf8(body) else {
        return None;
    };
    if text.contains("ServerError|invalid_credentials") {
        Some(axum::http::StatusCode::UNAUTHORIZED)
    } else if text.contains("ServerError|password_length")
        || text.contains("ServerError|setup_invalid")
    {
        Some(axum::http::StatusCode::BAD_REQUEST)
    } else if text.contains("ServerError|not_found") {
        Some(axum::http::StatusCode::NOT_FOUND)
    } else {
        None
    }
}

#[cfg(not(feature = "ssr"))]
pub fn main() {
    // Client hydration entry is in lib.rs.
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::client_status_for_auth_body;

    #[test]
    fn known_auth_failures_are_client_errors() {
        assert_eq!(
            client_status_for_auth_body(b"ServerError|invalid_credentials"),
            Some(axum::http::StatusCode::UNAUTHORIZED)
        );
        assert_eq!(
            client_status_for_auth_body(b"ServerError|password_length"),
            Some(axum::http::StatusCode::BAD_REQUEST)
        );
        assert_eq!(
            client_status_for_auth_body(b"ServerError|setup_invalid"),
            Some(axum::http::StatusCode::BAD_REQUEST)
        );
        assert_eq!(
            client_status_for_auth_body(b"ServerError|not_found"),
            Some(axum::http::StatusCode::NOT_FOUND)
        );
        assert_eq!(
            client_status_for_auth_body(b"ServerError|unavailable"),
            None
        );
        assert_eq!(
            client_status_for_auth_body(b"error returned from database: relation"),
            None
        );
    }
}
