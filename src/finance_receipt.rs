use crate::auth::session;
use crate::models::finance_expense::FinanceExpenseError;
use crate::models::finance_receipt::{
    MAX_RECEIPT_BYTES, delete_private_receipt, delete_receipt, load_private_receipt, load_receipt,
    save_private_receipt, save_receipt,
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
        .route(
            "/api/finance/private/{expense_id}/receipt",
            get(download_private_receipt)
                .post(upload_private_receipt)
                .delete(remove_private_receipt),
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
        Ok((name, bytes)) => pdf_response(name, bytes),
        Err(error) => receipt_error(error),
    }
}

async fn upload_receipt(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(expense_id): Path<Uuid>,
    multipart: Multipart,
) -> Response {
    if let Err(status) = require_finance(&state, &jar).await {
        return status.into_response();
    }
    match read_receipt_upload(multipart).await {
        Ok((filename, bytes)) => {
            match save_receipt(&state.pool, expense_id, &filename, &bytes).await {
                Ok(_) => StatusCode::NO_CONTENT.into_response(),
                Err(error) => receipt_error(error),
            }
        }
        Err(error) => upload_error(error),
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

async fn download_private_receipt(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(expense_id): Path<Uuid>,
) -> Response {
    let member = match require_finance_member(&state, &jar).await {
        Ok(member) => member,
        Err(status) => return status.into_response(),
    };
    match load_private_receipt(&state.pool, member.id, expense_id).await {
        Ok((name, bytes)) => pdf_response(name, bytes),
        Err(error) => receipt_error(error),
    }
}

async fn upload_private_receipt(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(expense_id): Path<Uuid>,
    multipart: Multipart,
) -> Response {
    let member = match require_finance_member(&state, &jar).await {
        Ok(member) => member,
        Err(status) => return status.into_response(),
    };
    match read_receipt_upload(multipart).await {
        Ok((filename, bytes)) => {
            match save_private_receipt(&state.pool, member.id, expense_id, &filename, &bytes).await
            {
                Ok(_) => StatusCode::NO_CONTENT.into_response(),
                Err(error) => receipt_error(error),
            }
        }
        Err(error) => upload_error(error),
    }
}

async fn remove_private_receipt(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(expense_id): Path<Uuid>,
) -> Response {
    let member = match require_finance_member(&state, &jar).await {
        Ok(member) => member,
        Err(status) => return status.into_response(),
    };
    match delete_private_receipt(&state.pool, member.id, expense_id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => receipt_error(error),
    }
}

async fn require_finance(state: &AppState, jar: &CookieJar) -> Result<(), StatusCode> {
    require_finance_member(state, jar).await.map(|_| ())
}

async fn require_finance_member(
    state: &AppState,
    jar: &CookieJar,
) -> Result<crate::models::Member, StatusCode> {
    match session::member_from_session(&state.pool, jar).await {
        Ok(Some(member)) if member.role.can_access_finance() => Ok(member),
        Ok(Some(_)) => Err(StatusCode::FORBIDDEN),
        Ok(None) => Err(StatusCode::UNAUTHORIZED),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

enum ReceiptUploadError {
    MissingFile,
    TooLarge,
}

async fn read_receipt_upload(
    mut multipart: Multipart,
) -> Result<(String, Vec<u8>), ReceiptUploadError> {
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
            Ok(data) => bytes = Some(data.to_vec()),
            Err(_) => return Err(ReceiptUploadError::TooLarge),
        }
    }
    bytes
        .map(|bytes| (filename, bytes))
        .ok_or(ReceiptUploadError::MissingFile)
}

fn upload_error(error: ReceiptUploadError) -> Response {
    match error {
        ReceiptUploadError::MissingFile => {
            (StatusCode::BAD_REQUEST, "Choose a PDF file").into_response()
        }
        ReceiptUploadError::TooLarge => (
            StatusCode::BAD_REQUEST,
            "The PDF file must be 10 MB or smaller",
        )
            .into_response(),
    }
}

fn pdf_response(name: String, bytes: Vec<u8>) -> Response {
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

fn receipt_error(error: FinanceExpenseError) -> Response {
    let status = match error {
        FinanceExpenseError::NotFound => StatusCode::NOT_FOUND,
        FinanceExpenseError::Invalid(_) => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, error.to_string()).into_response()
}
