use crate::auth::session;
use crate::models::ProgramEntryRef;
use crate::models::discussion::{
    IncomingFile, MAX_ATTACHMENT_BYTES, MAX_ATTACHMENTS_PER_COMMENT, attachment_path,
    create_comment, load_attachment,
};
use crate::state::AppState;
use axum::Router;
use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum_extra::extract::CookieJar;
use uuid::Uuid;

const MAX_COMMENT_UPLOAD_BYTES: usize =
    MAX_ATTACHMENTS_PER_COMMENT * MAX_ATTACHMENT_BYTES + 1024 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/discussion/comments", post(create))
        .route("/api/discussion/attachments/{id}", get(download))
        .route("/api/files", post(upload_page_files))
        .route("/api/files/{id}", get(download_page_file))
        .layer(DefaultBodyLimit::max(MAX_COMMENT_UPLOAD_BYTES))
}

async fn create(State(state): State<AppState>, jar: CookieJar, multipart: Multipart) -> Response {
    let member = match require_member(&state, &jar).await {
        Ok(member) => member,
        Err(status) => return status.into_response(),
    };
    match read_comment_upload(multipart).await {
        Ok(mut upload) => {
            if let Some(parent_id) = upload.parent_id {
                match crate::models::discussion::target_for_comment(&state.pool, parent_id).await {
                    Ok(target) => upload.target = target,
                    Err(error) => {
                        return (StatusCode::BAD_REQUEST, error.to_string()).into_response();
                    }
                }
            }
            match create_comment(
                &state.pool,
                upload.target,
                upload.parent_id,
                member.id,
                &member.name,
                &upload.body,
                &upload.files,
                upload.thread,
            )
            .await
            {
                Ok(_) => StatusCode::NO_CONTENT.into_response(),
                Err(error) => (StatusCode::BAD_REQUEST, error.to_string()).into_response(),
            }
        }
        Err(message) => (StatusCode::BAD_REQUEST, message).into_response(),
    }
}

async fn download(State(state): State<AppState>, jar: CookieJar, Path(id): Path<Uuid>) -> Response {
    if require_member(&state, &jar).await.is_err() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Ok((target, file_name, content_type)) = load_attachment(&state.pool, id).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(attachment_path(target, id)).await {
        Ok(bytes) => attachment_response(file_name, content_type, bytes),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn upload_page_files(
    State(state): State<AppState>,
    jar: CookieJar,
    multipart: Multipart,
) -> Response {
    let member = match require_member(&state, &jar).await {
        Ok(member) => member,
        Err(status) => return status.into_response(),
    };
    match read_page_upload(multipart).await {
        Ok((target, files)) => {
            match crate::models::page_files::save_files(&state.pool, target, member.id, &files)
                .await
            {
                Ok(()) => {
                    crate::models::discussion::mark_open_in_progress(
                        &state.pool,
                        target,
                        member.id,
                        &member.name,
                    )
                    .await;
                    StatusCode::NO_CONTENT.into_response()
                }
                Err(error) => (StatusCode::BAD_REQUEST, error.to_string()).into_response(),
            }
        }
        Err(message) => (StatusCode::BAD_REQUEST, message).into_response(),
    }
}

async fn download_page_file(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(id): Path<Uuid>,
) -> Response {
    if require_member(&state, &jar).await.is_err() {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Ok((target, file_name, content_type)) =
        crate::models::page_files::load_file(&state.pool, id).await
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(attachment_path(target, id)).await {
        Ok(bytes) => attachment_response(file_name, content_type, bytes),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn read_page_upload(
    mut multipart: Multipart,
) -> Result<(ProgramEntryRef, Vec<IncomingFile>), String> {
    let mut item_id = None;
    let mut medley_id = None;
    let mut files = Vec::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| "The upload could not be read".to_string())?
    {
        match field.name() {
            Some("item_id") => item_id = parse_uuid(field.text().await.ok()),
            Some("medley_id") => medley_id = parse_uuid(field.text().await.ok()),
            Some("file") => {
                let file_name = field.file_name().unwrap_or("file").to_string();
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|_| "Each file must be 10 MB or smaller".to_string())?;
                files.push(IncomingFile {
                    file_name,
                    bytes: bytes.to_vec(),
                });
            }
            _ => {}
        }
    }
    let target = match (item_id, medley_id) {
        (Some(id), None) => ProgramEntryRef::Song(id),
        (None, Some(id)) => ProgramEntryRef::Medley(id),
        _ => return Err("Choose a song or a medley".into()),
    };
    Ok((target, files))
}

async fn require_member(
    state: &AppState,
    jar: &CookieJar,
) -> Result<crate::models::Member, StatusCode> {
    match session::member_from_session(&state.pool, jar).await {
        Ok(Some(member)) => Ok(member),
        Ok(None) => Err(StatusCode::UNAUTHORIZED),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

struct CommentUpload {
    target: ProgramEntryRef,
    parent_id: Option<Uuid>,
    thread: bool,
    body: String,
    files: Vec<IncomingFile>,
}

async fn read_comment_upload(mut multipart: Multipart) -> Result<CommentUpload, String> {
    let mut item_id = None;
    let mut medley_id = None;
    let mut parent_id = None;
    let mut thread = false;
    let mut body = String::new();
    let mut files = Vec::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| "The upload could not be read".to_string())?
    {
        match field.name() {
            Some("item_id") => item_id = parse_uuid(field.text().await.ok()),
            Some("medley_id") => medley_id = parse_uuid(field.text().await.ok()),
            Some("parent_id") => parent_id = parse_uuid(field.text().await.ok()),
            Some("thread") => thread = field.text().await.ok().as_deref() == Some("true"),
            Some("body") => body = field.text().await.unwrap_or_default(),
            Some("file") => {
                let file_name = field.file_name().unwrap_or("file").to_string();
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|_| "Each file must be 10 MB or smaller".to_string())?;
                files.push(IncomingFile {
                    file_name,
                    bytes: bytes.to_vec(),
                });
            }
            _ => {}
        }
    }
    let target = match (item_id, medley_id, parent_id) {
        (Some(id), None, _) => ProgramEntryRef::Song(id),
        (None, Some(id), _) => ProgramEntryRef::Medley(id),
        (None, None, Some(_)) => ProgramEntryRef::Song(Uuid::nil()),
        _ => return Err("Choose a song or a medley".into()),
    };
    Ok(CommentUpload {
        target,
        parent_id,
        thread,
        body,
        files,
    })
}

fn parse_uuid(value: Option<String>) -> Option<Uuid> {
    value.and_then(|value| Uuid::parse_str(value.trim()).ok())
}

fn attachment_response(file_name: String, content_type: String, bytes: Vec<u8>) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!(
            "attachment; filename*=UTF-8''{}",
            encode_filename(&file_name)
        ))
        .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    (headers, bytes).into_response()
}

fn encode_filename(name: &str) -> String {
    let mut encoded = String::new();
    for byte in name.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => {
                encoded.push(*byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}
