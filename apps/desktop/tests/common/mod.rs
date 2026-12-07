//! Tauri's mock runtime with the desktop state, for the lifecycle tests.
#![allow(dead_code)]

use std::sync::Arc;

use ocash_desktop::keychain::MemoryKeyStore;
use ocash_desktop::windows::Desktop;
use serde_json::{Value, json};
use tauri::test::{INVOKE_KEY, MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager, WebviewWindow, WebviewWindowBuilder};

pub const PASSPHRASE: &str = "glacier tulip mortar violin";

pub struct Harness {
    _dir: tempfile::TempDir,
    pub dir: std::path::PathBuf,
    pub keys: Arc<MemoryKeyStore>,
    pub app: App<MockRuntime>,
}

impl Harness {
    pub fn new() -> Harness {
        let dir = tempfile::tempdir().unwrap();
        let keys = Arc::new(MemoryKeyStore::default());
        let desktop = Desktop::new(Box::new(keys.clone()));
        let app = ocash_desktop::configure(mock_builder(), desktop)
            .build(mock_context(noop_assets()))
            .unwrap();
        Harness {
            dir: dir.path().canonicalize().unwrap(),
            _dir: dir,
            keys,
            app,
        }
    }

    pub fn window(&self, label: &str) -> WebviewWindow<MockRuntime> {
        WebviewWindowBuilder::new(&self.app, label, Default::default())
            .build()
            .unwrap()
    }

    pub fn desktop(&self) -> &Desktop {
        self.app.state::<Desktop>().inner()
    }

    /// Creates a plain book called `name` from window `w` and returns its path.
    pub fn create_plain(&self, w: &WebviewWindow<MockRuntime>, name: &str) -> String {
        let out = ok(
            w,
            "create_book",
            json!({
                "folder": self.dir.to_str().unwrap(), "name": name, "default_currency": "EUR",
                "protection": {"kind": "none"}, "remember": false
            }),
        );
        self.dir
            .join(out["file_name"].as_str().unwrap())
            .to_str()
            .unwrap()
            .to_owned()
    }
}

pub fn call(w: &WebviewWindow<MockRuntime>, name: &str, request: Value) -> Result<Value, Value> {
    let response = tauri::test::get_ipc_response(
        w,
        InvokeRequest {
            cmd: "api".into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: if cfg!(windows) {
                "http://tauri.localhost"
            } else {
                "tauri://localhost"
            }
            .parse()
            .unwrap(),
            body: tauri::ipc::InvokeBody::Json(json!({"name": name, "request": request})),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )?;
    Ok(response.deserialize::<Value>().unwrap())
}

pub fn ok(w: &WebviewWindow<MockRuntime>, name: &str, request: Value) -> Value {
    call(w, name, request).unwrap_or_else(|e| panic!("{name}: {e}"))
}

pub fn code(w: &WebviewWindow<MockRuntime>, name: &str, request: Value) -> String {
    call(w, name, request).unwrap_err()["code"]
        .as_str()
        .unwrap()
        .to_owned()
}
