//! The webview may only show the app's own pages (NFR-SECURITY 6.4).

use tauri::Url;

/// Vite's dev server, allowed in debug builds only.
pub const DEV_SERVER: &str = "http://localhost:5173";

/// Whether `url` is one of the app's own pages.
#[must_use]
pub fn is_app_url(url: &Url) -> bool {
    let host = url.host_str();
    match url.scheme() {
        "tauri" => host == Some("localhost"),
        "http" | "https" if host == Some("tauri.localhost") => true,
        _ => {
            cfg!(debug_assertions)
                && Url::parse(DEV_SERVER).is_ok_and(|dev| dev.origin() == url.origin())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(url: &str) -> bool {
        is_app_url(&url.parse().unwrap())
    }

    #[test]
    fn remote_urls_are_not_app_urls() {
        assert!(app("tauri://localhost/index.html"));
        assert!(app("http://tauri.localhost/index.html"));
        assert!(!app("https://example.com/"));
        assert!(!app("tauri://evil.example/"));
        assert!(!app("http://localhost.evil.example/"));
        assert!(!app("file:///etc/passwd"));
        assert!(!app("http://localhost:5174/"));
    }
}
