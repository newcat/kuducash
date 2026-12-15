//! Copying a secret (the recovery key) to the clipboard. After 60 seconds the clipboard is
//! cleared, but only if it still holds the secret: whatever the user copied since stays
//! (NFR-SECURITY 2.4). Only a hash of the secret is kept for that check.

use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use kuducash_api::ApiError;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_clipboard_manager::ClipboardExt;
use zeroize::Zeroizing;

/// How long a copied secret stays on the clipboard.
pub const CLEAR_AFTER: Duration = Duration::from_secs(60);

/// The system clipboard's text.
pub trait Clipboard: Send + Sync {
    fn read(&self) -> Option<Zeroizing<String>>;
    /// Whether the text was written.
    fn write(&self, text: &str) -> bool;
    fn clear(&self);
}

/// Waits; tests pass a fake so no test waits a minute.
pub trait Sleeper: Send + Sync {
    fn sleep(&self, d: Duration);
}

/// The real clock.
pub struct ThreadSleeper;

impl Sleeper for ThreadSleeper {
    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }
}

pub struct SecretClipboard {
    clipboard: Arc<dyn Clipboard>,
    sleeper: Arc<dyn Sleeper>,
}

fn digest(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

impl SecretClipboard {
    #[must_use]
    pub fn new(clipboard: Arc<dyn Clipboard>, sleeper: Arc<dyn Sleeper>) -> SecretClipboard {
        SecretClipboard { clipboard, sleeper }
    }

    /// Copies `text` and starts the timer that clears it; the handle is for tests.
    pub fn copy(&self, text: &str) -> Result<JoinHandle<()>, ApiError> {
        if !self.clipboard.write(text) {
            return Err(ApiError::new("clipboard.failed"));
        }
        let hash = digest(text);
        let clipboard = Arc::clone(&self.clipboard);
        let sleeper = Arc::clone(&self.sleeper);
        Ok(std::thread::spawn(move || {
            sleeper.sleep(CLEAR_AFTER);
            if clipboard.read().is_some_and(|now| digest(&now) == hash) {
                clipboard.clear();
            }
        }))
    }
}

/// The system clipboard through `tauri-plugin-clipboard-manager`.
pub struct TauriClipboard<R: Runtime>(pub AppHandle<R>);

impl<R: Runtime> TauriClipboard<R> {
    fn available(&self) -> bool {
        // Without the plugin (tests), `clipboard()` would panic.
        self.0
            .try_state::<tauri_plugin_clipboard_manager::Clipboard<R>>()
            .is_some()
    }
}

impl<R: Runtime> Clipboard for TauriClipboard<R> {
    fn read(&self) -> Option<Zeroizing<String>> {
        if !self.available() {
            return None;
        }
        self.0.clipboard().read_text().ok().map(Zeroizing::new)
    }

    fn write(&self, text: &str) -> bool {
        self.available() && self.0.clipboard().write_text(text).is_ok()
    }

    fn clear(&self) {
        if self.available() && self.0.clipboard().clear().is_err() {
            tracing::warn!(
                code = "clipboard.clear_failed",
                "clearing the clipboard failed"
            );
        }
    }
}
