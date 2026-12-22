//! Tauri's mock runtime with the desktop state, for the lifecycle tests.
#![allow(dead_code)]

pub mod price;

use std::sync::Arc;

use kuducash_desktop::keychain::{KeyStore, MemoryKeyStore};
use kuducash_desktop::windows::Desktop;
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
        let keys = Arc::new(MemoryKeyStore::default());
        Harness::with_store(keys.clone(), Box::new(keys))
    }

    /// A harness whose desktop uses `store` as its keychain; `keys` stays empty unless
    /// `store` is `keys`.
    pub fn with_store(keys: Arc<MemoryKeyStore>, store: Box<dyn KeyStore>) -> Harness {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Desktop::new(store);
        let app = kuducash_desktop::configure(mock_builder(), desktop)
            .build(mock_context(noop_assets()))
            .unwrap();
        Harness {
            dir: dir.path().canonicalize().unwrap(),
            _dir: dir,
            keys,
            app,
        }
    }

    /// A harness whose price providers run on `env` (fakes of the engine and the network).
    pub fn with_price_env(env: Arc<kuducash_app::price_run::PriceEnv>) -> Harness {
        let keys = Arc::new(MemoryKeyStore::default());
        let dir = tempfile::tempdir().unwrap();
        let desktop = Desktop::with_price_env(Box::new(keys.clone()), env);
        let app = kuducash_desktop::configure(mock_builder(), desktop)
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

impl Harness {
    /// Creates a protected book called `name` from window `w`; returns its path and id.
    pub fn create_protected(
        &self,
        w: &WebviewWindow<MockRuntime>,
        name: &str,
        remember: bool,
    ) -> (String, String) {
        let out = ok(
            w,
            "create_book",
            json!({
                "folder": self.dir.to_str().unwrap(), "name": name, "default_currency": "EUR",
                "protection": {"kind": "passphrase", "passphrase": PASSPHRASE},
                "remember": remember
            }),
        );
        let path = self.dir.join(out["file_name"].as_str().unwrap());
        (
            path.to_str().unwrap().to_owned(),
            out["book"]["book_id"].as_str().unwrap().to_owned(),
        )
    }
}

pub fn history_len(w: &WebviewWindow<MockRuntime>) -> usize {
    ok(
        w,
        "history",
        json!({"before_seq": null, "limit": 100, "filter": {}}),
    )
    .as_array()
    .unwrap()
    .len()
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
