//! Security settings shared by both transports (NFR-SECURITY 6).

/// The Content-Security-Policy of NFR-SECURITY 6.1. The server sends it on every
/// response; the desktop shell configures the same text in `tauri.conf.json`.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
