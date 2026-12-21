//! The API contract of KuduCash (ADR 0003): request and response types, the error type, and
//! the TypeScript types generated from them. Both transports (Tauri IPC and
//! `POST /api/v1/<name>`) expose exactly this contract.
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]
#![warn(clippy::must_use_candidate, clippy::return_self_not_must_use)]

mod dispatch;
pub mod dto;
pub mod error;
pub mod import;
pub mod message_keys;
pub mod operations;
pub mod price_run;
pub mod security;
pub mod statement;
pub mod typescript;
pub mod wire;

pub use error::{ApiError, ErrorKind};
pub use operations::{
    OPERATIONS, Operation, Scope, call_any, call_book, call_library, parse_request, to_response,
};
