//! One job: the routes of a project's terminals, and the socket one is typed in through.
use super::failure::ErrorBody;
use super::guard::beyond_this_machine;
use super::transport::EnvJson;
use super::{AppState, Failure};
use axum::Json;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use shadows_core::{ProjectId, StorageError, TerminalFrame, TerminalView, TerminalViewer};

/// The project's open terminals, oldest first.
#[utoipa::path(get, path = "/api/projects/{id}/terminals", tag = "environment",
    operation_id = "project_terminals", params(("id" = ProjectId, Path)),
    responses((status = 200, body = [TerminalView])))]
pub(super) async fn list(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
) -> Json<Vec<TerminalView>> {
    Json(s.core.environment().terminals(&id))
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub(super) struct TerminalSize {
    cols: u16,
    rows: u16,
}

/// Opens the person's shell in the project's folder. It stays open until it is closed, its
/// shell ends, or the daemon stops, whether or not a page shows it.
#[utoipa::path(post, path = "/api/projects/{id}/terminals", tag = "environment",
    operation_id = "open_project_terminal", params(("id" = ProjectId, Path)),
    request_body = TerminalSize,
    responses((status = 200, body = TerminalView), (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody), (status = 409, body = ErrorBody),
        (status = 422, body = ErrorBody), (status = 500, body = ErrorBody)))]
pub(super) async fn open(
    State(s): State<AppState>,
    Path(id): Path<ProjectId>,
    headers: HeaderMap,
    EnvJson(size): EnvJson<TerminalSize>,
) -> Result<Json<TerminalView>, Failure> {
    if let Some(refused) = beyond_this_machine(&headers) {
        return Err(refused);
    }
    let terminal = s
        .core
        .environment()
        .open_terminal(&id, size.cols, size.rows);
    Ok(Json(terminal.await?))
}

/// Closes a terminal and what runs in it.
#[utoipa::path(delete, path = "/api/projects/{id}/terminals/{terminal}", tag = "environment",
    operation_id = "close_project_terminal",
    params(("id" = ProjectId, Path), ("terminal" = String, Path)),
    responses((status = 204)))]
pub(super) async fn close(
    State(s): State<AppState>,
    Path((id, terminal)): Path<(ProjectId, String)>,
) -> StatusCode {
    s.core.environment().close_terminal(&id, &terminal);
    StatusCode::NO_CONTENT
}

/// What a page sends as text; what is typed goes as binary.
#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Control {
    Resize { cols: u16, rows: u16 },
}

/// A WebSocket. Core sends the terminal's last output and then what it prints as binary
/// messages, and `{"type":"ended","code":n}` as text at the end; the page sends what is typed as
/// binary and `{"type":"resize","cols":n,"rows":n}` as text.
#[utoipa::path(get, path = "/api/projects/{id}/terminals/{terminal}/socket",
    tag = "environment", operation_id = "project_terminal_socket",
    params(("id" = ProjectId, Path), ("terminal" = String, Path)),
    responses((status = 101, description = "Switching to the WebSocket"),
        (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub(super) async fn socket(
    State(s): State<AppState>,
    Path((id, terminal)): Path<(ProjectId, String)>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Result<Response, Failure> {
    if let Some(refused) = beyond_this_machine(&headers) {
        return Err(refused);
    }
    let viewer = s
        .core
        .environment()
        .view_terminal(&id, &terminal)
        .ok_or(StorageError::NotFound("terminal"))?;
    Ok(upgrade
        .max_message_size(1 << 20)
        .on_upgrade(move |socket| serve(socket, viewer, s.shutdown)))
}

async fn serve(
    mut socket: WebSocket,
    mut viewer: TerminalViewer,
    mut stop: tokio::sync::watch::Receiver<bool>,
) {
    let backlog = std::mem::take(&mut viewer.backlog);
    if !backlog.is_empty() && socket.send(Message::Binary(backlog.into())).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            biased;
            () = async { let _ = stop.wait_for(|stopping| *stopping).await; } => return,
            message = socket.recv() => match message {
                Some(Ok(Message::Binary(typed))) => {
                    if viewer.write(typed.to_vec()).await.is_err() {
                        return;
                    }
                }
                Some(Ok(Message::Text(text))) => {
                    if let Ok(Control::Resize { cols, rows }) = serde_json::from_str(&text) {
                        let _ = viewer.resize(cols, rows);
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
            },
            frame = viewer.next() => {
                let sent = match frame {
                    TerminalFrame::Bytes(bytes) => {
                        socket.send(Message::Binary(bytes.to_vec().into())).await
                    }
                    // Closing makes the page open it again and read its last output whole.
                    TerminalFrame::Lost => return,
                    TerminalFrame::Ended(code) => {
                        let text = serde_json::json!({"type": "ended", "code": code}).to_string();
                        let _ = socket.send(Message::Text(text.into())).await;
                        return;
                    }
                };
                if sent.is_err() {
                    return;
                }
            }
        }
    }
}
