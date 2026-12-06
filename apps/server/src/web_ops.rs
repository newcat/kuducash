//! The web-mode operations: the start screen, unlocking and sessions (NFR-SECURITY 4–5,
//! FEAT-UNLOCK §6).

use axum::http::HeaderMap;
use axum::response::Response;
use ocash_api::dto::lifecycle::ServerInfoDto;
use ocash_api::{ApiError, to_response};
use serde_json::Value;

use crate::AppState;
use crate::api::respond;
use crate::client::Client;

pub async fn handle(
    state: &AppState,
    _client: Client,
    _headers: &HeaderMap,
    name: &str,
    _request: Value,
) -> Response {
    let result = match name {
        "server_info" => to_response(&ServerInfoDto {
            show_book_list: state.config.show_book_list,
            unlock_allowed: true,
            idle_timeout_minutes: state.config.idle_timeout_minutes,
            session_max_hours: state.config.session_max_hours,
        }),
        _ => Err(ApiError::unknown_operation()),
    };
    respond(result)
}
