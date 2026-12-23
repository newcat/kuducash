//! The desktop `api` command (ADR 0003), driven through Tauri's mock runtime.

use std::path::Path;
use std::sync::Arc;

use kuducash_desktop::keychain::{KeyStore, MemoryKeyStore};
use kuducash_desktop::windows::Desktop;
use serde_json::{Value, json};
use tauri::test::{INVOKE_KEY, MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewWindow, WebviewWindowBuilder};

const PASSPHRASE: &str = "glacier tulip mortar violin";

struct Harness {
    _dir: tempfile::TempDir,
    dir: std::path::PathBuf,
    keys: Arc<MemoryKeyStore>,
    app: App<MockRuntime>,
}

impl Harness {
    fn new() -> Harness {
        let dir = tempfile::tempdir().unwrap();
        let keys = Arc::new(MemoryKeyStore::default());
        let desktop = Desktop::new(Box::new(keys.clone()));
        let app = kuducash_desktop::configure(mock_builder(), desktop)
            .build(mock_context(noop_assets()))
            .unwrap();
        Harness {
            dir: dir.path().to_owned(),
            _dir: dir,
            keys,
            app,
        }
    }

    fn window(&self, label: &str) -> WebviewWindow<MockRuntime> {
        WebviewWindowBuilder::new(&self.app, label, Default::default())
            .build()
            .unwrap()
    }

    fn desktop(&self) -> &Desktop {
        use tauri::Manager;
        self.app.state::<Desktop>().inner()
    }
}

fn call(w: &WebviewWindow<MockRuntime>, name: &str, request: Value) -> Result<Value, Value> {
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

fn ok(w: &WebviewWindow<MockRuntime>, name: &str, request: Value) -> Value {
    call(w, name, request).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn code(w: &WebviewWindow<MockRuntime>, name: &str, request: Value) -> String {
    call(w, name, request).unwrap_err()["code"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn plain_book(dir: &Path) -> String {
    use kuducash_storage_sqlite::{Encryption, NewBook, create_book};
    let path = dir.join("plain.kuducash");
    create_book(
        NewBook {
            path: &path,
            name: None,
            default_currency: "EUR",
            encryption: Encryption::None,
            origin: kuducash_app::Origin::Desktop,
        },
        &kuducash_app::SystemClock,
    )
    .unwrap()
    .close()
    .unwrap();
    path.display().to_string()
}

/// An encrypted book; returns (path, recovery key, raw key bytes, book id).
fn encrypted_book(dir: &Path) -> (String, String, Vec<u8>, String) {
    use kuducash_storage_sqlite::{Encryption, NewBook, Passphrase, create_book};
    let path = dir.join("enc.kuducash");
    let book = create_book(
        NewBook {
            path: &path,
            name: None,
            default_currency: "EUR",
            encryption: Encryption::Passphrase(Passphrase::new(PASSPHRASE).unwrap()),
            origin: kuducash_app::Origin::Desktop,
        },
        &kuducash_app::SystemClock,
    )
    .unwrap();
    let raw = book.raw_key().unwrap().as_bytes().to_vec();
    let recovery = kuducash_app::recovery_key::encode(book.raw_key().unwrap()).to_string();
    let id = book.book_id().unwrap().to_string();
    book.close().unwrap();
    (path.display().to_string(), recovery, raw, id)
}

fn open(path: &str, key: Value, remember: bool) -> Value {
    json!({"path": path, "key": key, "remember": remember})
}

fn recovery(key: &str) -> Value {
    json!({"kind": "recovery_key", "recovery_key": key})
}

fn account(w: &WebviewWindow<MockRuntime>, name: &str, class: &str) -> String {
    let r = ok(
        w,
        "create_account",
        json!({"draft": {
            "name": name, "class": class, "kind": null,
            "commodity": {"kind": "currency", "code": "EUR"},
            "parent": null, "placeholder": false, "hidden": false,
            "code": null, "description": null, "notes": null
        }}),
    );
    r["value"]["id"].as_str().unwrap().to_owned()
}

#[test]
fn book_operations_run_on_the_windows_book() {
    let h = Harness::new();
    let path = plain_book(&h.dir);
    let w = h.window("main");
    let r = ok(&w, "open_book", open(&path, Value::Null, false));
    assert_eq!(r["result"]["kind"], "opened", "{r}");
    assert_eq!(r["remembered_key_failed"], false);
    let checking = account(&w, "Checking", "asset");
    let page = ok(
        &w,
        "register_page",
        json!({"query": {"scope": {"account": checking, "include_subaccounts": false}, "order": "newest_first", "sign": "plain", "filter": null}, "offset": 0, "limit": 10}),
    );
    assert_eq!(page["total"], 0);
    let history = ok(
        &w,
        "history",
        json!({"before_seq": null, "limit": 5, "filter": {}}),
    );
    assert_eq!(
        history.as_array().unwrap().last().unwrap()["origin"],
        "desktop"
    );
}

#[test]
fn m6b_account_operations_are_routed() {
    let h = Harness::new();
    let path = plain_book(&h.dir);
    let w = h.window("main");
    ok(&w, "open_book", open(&path, Value::Null, false));
    let checking = account(&w, "Checking", "asset");
    let usage = ok(
        &w,
        "account_usage",
        json!({"id": checking, "today": "2026-12-07"}),
    );
    assert_eq!(usage["children"], 0);
    let r = ok(
        &w,
        "rename_account",
        json!({"id": checking, "name": "Giro"}),
    );
    assert_eq!(r["value"]["name"], "Giro");
}

#[test]
fn nfr_performance_ac3_desktop_caps_page_sizes() {
    let h = Harness::new();
    let path = plain_book(&h.dir);
    let w = h.window("main");
    ok(&w, "open_book", open(&path, Value::Null, false));
    let checking = account(&w, "Checking", "asset");
    let requests = [
        (
            "securities_page",
            json!({"date": "2026-12-09", "language": "en", "offset": 0, "limit": 501}),
        ),
        (
            "price_update_page",
            json!({"date": "2026-03-01", "show_all": false, "offset": 0, "limit": 501}),
        ),
        (
            "price_list",
            json!({"commodity": checking, "user_only": false, "offset": 0, "limit": 501}),
        ),
        (
            "register_page",
            json!({"query": {"scope": {"account": checking, "include_subaccounts": false}, "order": "newest_first", "sign": "plain", "filter": null}, "offset": 0, "limit": 501}),
        ),
        (
            "search_page",
            json!({"criteria": {"terms": [], "close_matches": false, "from": null, "to": null, "account": null, "amount_from": null, "amount_to": null, "status": null, "sort": {"key": "date", "descending": true}, "language": "en", "sign": "plain"}, "today": "2026-03-01", "offset": 0, "limit": 501}),
        ),
        (
            "description_suggestions",
            json!({"account": checking, "query": "a", "limit": 501}),
        ),
        (
            "history",
            json!({"before_seq": null, "limit": 501, "filter": {}}),
        ),
        (
            "history_item",
            json!({"entity": {"kind": "account", "id": checking}, "before_seq": null, "limit": 501, "sign": "plain"}),
        ),
        (
            "reconcile_page",
            json!({"query": {"account": checking, "sign": "plain", "include_later": false, "terms": []}, "offset": 0, "limit": 501}),
        ),
        (
            "sidebar_balances",
            json!({"today": "2026-03-01", "period": "this_month", "sign_mode": "plain", "offset": 0, "limit": 501}),
        ),
        ("list_accounts", json!({"offset": 0, "limit": 501})),
        ("list_commodities", json!({"offset": 0, "limit": 501})),
        (
            "import_items",
            json!({"source": "none", "list": "problems", "offset": 0, "limit": 501}),
        ),
        (
            "statement_lines",
            json!({"source": "none", "filter": "all", "text": "", "offset": 0, "limit": 501}),
        ),
    ];
    let lists: Vec<_> = kuducash_api::OPERATIONS
        .iter()
        .filter(|o| o.list)
        .map(|o| o.name)
        .collect();
    assert_eq!(lists, requests.iter().map(|r| r.0).collect::<Vec<_>>());
    for (name, req) in requests {
        assert_eq!(code(&w, name, req), "app.page_size", "{name}");
    }
}

#[test]
fn feat_reports_basic_report_operations_are_routed() {
    let h = Harness::new();
    let path = plain_book(&h.dir);
    let w = h.window("main");
    ok(&w, "open_book", open(&path, Value::Null, false));
    let request = json!({"period": {"kind": "last_12_months"}, "today": "2026-03-01"});
    let empty = ok(&w, "report_income_and_spending", request.clone());
    assert_eq!(empty["kind"], "empty_book");
    let checking = account(&w, "Checking", "asset");
    let food = account(&w, "Food", "expense");
    let eur = ok(&w, "list_commodities", json!({"offset": 0, "limit": 10}))["rows"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let draft = json!({
        "currency": eur, "post_date": "2026-03-01", "number": null,
        "description": "Bakery", "notes": null,
        "splits": [
            {"id": null, "account": checking, "value": "-4.00", "amount": "-4.00", "memo": "",
             "action": null, "reconcile": {"kind": "not_reconciled"}},
            {"id": null, "account": food, "value": "4.00", "amount": "4.00", "memo": "",
             "action": null, "reconcile": {"kind": "not_reconciled"}}
        ]
    });
    ok(&w, "create_transaction", json!({"draft": draft}));
    let r = ok(&w, "report_income_and_spending", request);
    assert_eq!(r["kind"], "ready", "{r}");
    assert_eq!(r["report"]["spending"]["known"]["amount"], "4.00");
}

#[test]
fn feat_overview_ac9_recent_transactions_are_routed() {
    let h = Harness::new();
    let path = plain_book(&h.dir);
    let w = h.window("main");
    ok(&w, "open_book", open(&path, Value::Null, false));
    let rows = ok(
        &w,
        "recent_transactions",
        json!({"today": "2026-03-01", "limit": 5}),
    );
    assert_eq!(rows, json!([]));
    assert_eq!(
        code(
            &w,
            "recent_transactions",
            json!({"today": "2026-03-01", "limit": 0})
        ),
        "overview.limit"
    );
}

#[test]
fn web_operations_are_not_exposed() {
    let h = Harness::new();
    let w = h.window("main");
    for name in ["unlock", "server_info", "lock_everywhere", "nope"] {
        assert_eq!(code(&w, name, json!({})), "api.unknown_operation", "{name}");
    }
    let r = ok(
        &w,
        "estimate_passphrase",
        json!({"passphrase": "correcthorse", "book_name": "b", "file_name": "b.kuducash"}),
    );
    assert_eq!(r["weak"], true);
}

#[test]
fn no_book_in_window_is_session_missing() {
    let h = Harness::new();
    let w = h.window("main");
    assert_eq!(code(&w, "peek_undo", json!({})), "session.missing");
    assert_eq!(code(&w, "forget_device", json!({})), "session.missing");
}

#[test]
fn nfr_security_ac21_remember_stores_the_derived_key_under_the_book_id() {
    let h = Harness::new();
    let (path, recovery_key, raw, id) = encrypted_book(&h.dir);
    let w = h.window("main");
    let r = ok(&w, "open_book", open(&path, recovery(&recovery_key), true));
    assert_eq!(r["result"]["kind"], "opened", "{r}");
    let stored = h
        .keys
        .get(&id)
        .unwrap()
        .expect("an entry under the book id");
    assert_eq!(stored.as_slice(), raw.as_slice());
    for (account, secret) in h.keys.entries() {
        let text = String::from_utf8_lossy(&secret);
        assert!(!text.contains(PASSPHRASE), "{account}");
        assert!(
            !text.contains(&recovery_key) && !text.contains(&recovery_key.replace('-', "")),
            "{account}"
        );
    }
    assert_eq!(h.keys.entries().len(), 2, "the key and the path index");
}

#[test]
fn remembered_book_opens_without_a_key() {
    let h = Harness::new();
    let (path, recovery_key, ..) = encrypted_book(&h.dir);
    let w = h.window("main");
    ok(&w, "open_book", open(&path, recovery(&recovery_key), true));
    ok(&w, "close_book", json!({}));
    assert!(!h.desktop().library.is_open(Path::new(&path)));
    let r = ok(&w, "open_book", open(&path, Value::Null, false));
    assert_eq!(r["result"]["kind"], "opened", "{r}");
}

#[test]
fn stale_remembered_key_is_removed() {
    let h = Harness::new();
    let (path, recovery_key, _, id) = encrypted_book(&h.dir);
    let w = h.window("main");
    ok(&w, "open_book", open(&path, recovery(&recovery_key), true));
    ok(&w, "close_book", json!({}));
    h.keys.set(&id, &[7u8; 32]).unwrap();
    let r = ok(&w, "open_book", open(&path, Value::Null, false));
    assert_eq!(r["result"]["kind"], "needs_key", "{r}");
    assert_eq!(r["remembered_key_failed"], true);
    assert!(h.keys.entries().is_empty());
}

#[test]
fn forget_device_removes_the_entry() {
    let h = Harness::new();
    let (path, recovery_key, ..) = encrypted_book(&h.dir);
    let w = h.window("main");
    ok(&w, "open_book", open(&path, recovery(&recovery_key), true));
    assert_eq!(h.keys.entries().len(), 2);
    ok(&w, "forget_device", json!({}));
    assert!(h.keys.entries().is_empty());
    assert_eq!(ok(&w, "keychain_available", json!({}))["available"], true);
}

#[test]
fn lock_book_closes_the_book_for_every_window() {
    let h = Harness::new();
    let (path, recovery_key, ..) = encrypted_book(&h.dir);
    let main = h.window("main");
    let second = h.window("second");
    ok(
        &main,
        "open_book",
        open(&path, recovery(&recovery_key), false),
    );
    ok(
        &second,
        "open_book",
        open(&path, recovery(&recovery_key), false),
    );
    let history = json!({"before_seq": null, "limit": 500, "filter": {}});
    let before = ok(&main, "history", history.clone())
        .as_array()
        .unwrap()
        .len();
    ok(&main, "lock_book", json!({}));
    assert!(!h.desktop().library.is_open(Path::new(&path)));
    assert_eq!(code(&second, "peek_undo", json!({})), "session.locked");
    assert_eq!(code(&main, "peek_undo", json!({})), "session.missing");
    ok(
        &main,
        "open_book",
        open(&path, recovery(&recovery_key), false),
    );
    let after = ok(&main, "history", history).as_array().unwrap().len();
    assert_eq!(after, before, "locking writes no history entry");
}

#[test]
fn dom_book_ac17_two_windows_share_the_open_book() {
    let h = Harness::new();
    let path = plain_book(&h.dir);
    let main = h.window("main");
    let second = h.window("second");
    ok(&main, "open_book", open(&path, Value::Null, false));
    let r = ok(&second, "open_book", open(&path, Value::Null, false));
    assert_eq!(r["result"]["kind"], "opened", "no in_use: {r}");
    let checking = account(&main, "Checking", "asset");
    let food = account(&main, "Food", "expense");
    let _ = food;
    // The second window sees the first window's change and can undo it.
    let undone = ok(&second, "undo", json!({}));
    assert_eq!(undone["value"]["key"], "history.undo");
    let accounts_page = ok(
        &main,
        "register_page",
        json!({"query": {"scope": {"account": checking, "include_subaccounts": false}, "order": "newest_first", "sign": "plain", "filter": null}, "offset": 0, "limit": 1}),
    );
    assert_eq!(accounts_page["total"], 0);
}
