use crate::auth::session;
use crate::models::finance_expense::FinanceExpenseError;
use crate::models::finance_receipt::{
    MAX_RECEIPT_BYTES, delete_receipt, load_receipt, save_receipt,
};
use crate::state::AppState;
use axum::Router;
use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum_extra::extract::CookieJar;
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/finance/expense/{expense_id}/receipt",
            get(download_receipt)
                .post(upload_receipt)
                .delete(remove_receipt),
        )
        .layer(DefaultBodyLimit::max(MAX_RECEIPT_BYTES + 1024 * 1024))
}

async fn download_receipt(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(expense_id): Path<Uuid>,
) -> Response {
    if let Err(status) = require_finance(&state, &jar).await {
        return status.into_response();
    }
    match load_receipt(&state.pool, expense_id).await {
        Ok((name, bytes)) => {
            let mut headers = HeaderMap::new();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/pdf"),
            );
            headers.insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&format!(
                    "inline; filename=\"{}\"",
                    name.replace(['"', '\\'], "")
                ))
                .unwrap_or_else(|_| HeaderValue::from_static("inline")),
            );
            (headers, bytes).into_response()
        }
        Err(error) => receipt_error(error),
    }
}

async fn upload_receipt(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(expense_id): Path<Uuid>,
    mut multipart: Multipart,
) -> Response {
    if let Err(status) = require_finance(&state, &jar).await {
        return status.into_response();
    }

    let mut filename = String::from("receipt.pdf");
    let mut bytes = None;
    while let Ok(Some(field)) = multipart.next_field().await {
        if field.name() != Some("file") {
            continue;
        }
        if let Some(name) = field.file_name() {
            filename = name.to_string();
        }
        match field.bytes().await {
            Ok(data) => bytes = Some(data),
            Err(_) => {
                return (
                    StatusCode::BAD_REQUEST,
                    "The PDF file must be 10 MB or smaller",
                )
                    .into_response();
            }
        }
    }
    let Some(bytes) = bytes else {
        return (StatusCode::BAD_REQUEST, "Choose a PDF file").into_response();
    };
    match save_receipt(&state.pool, expense_id, &filename, &bytes).await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => receipt_error(error),
    }
}

async fn remove_receipt(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(expense_id): Path<Uuid>,
) -> Response {
    if let Err(status) = require_finance(&state, &jar).await {
        return status.into_response();
    }
    match delete_receipt(&state.pool, expense_id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => receipt_error(error),
    }
}

async fn require_finance(state: &AppState, jar: &CookieJar) -> Result<(), StatusCode> {
    match session::member_from_session(&state.pool, jar).await {
        Ok(Some(member)) if member.role.can_access_finance() => Ok(()),
        Ok(Some(_)) => Err(StatusCode::FORBIDDEN),
        Ok(None) => Err(StatusCode::UNAUTHORIZED),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

fn receipt_error(error: FinanceExpenseError) -> Response {
    let status = match error {
        FinanceExpenseError::NotFound => StatusCode::NOT_FOUND,
        FinanceExpenseError::Invalid(_) => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, error.to_string()).into_response()
}
