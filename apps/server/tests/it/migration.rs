//! Pending migrations in web mode (DOM-BOOK rule 17, plan decision 9).

use crate::common;

use common::{TestApp, config, encrypted_book};
use kuducash_app::Clock;
use kuducash_app::secret::{BookKey, RawKey};
use serde_json::json;

fn pending(app: &TestApp, dir: &std::path::Path, key: &str) -> String {
    let raw: RawKey = kuducash_app::recovery_key::parse(key).unwrap();
    let path = dir.join("enc.kuducash").canonicalize().unwrap();
    let now = app.clock.now();
    let (id, _) = app
        .state
        .sessions
        .create_pending(path, BookKey::Raw(raw), now, now);
    id.as_str().to_owned()
}

#[tokio::test]
async fn pending_session_only_allows_migrate_cancel_lock() {
    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "enc.kuducash", "Book");
    let app = TestApp::new(config(dir.path()));
    let cookie = pending(&app, dir.path(), &key);
    let r = app.call(&cookie, "book_overview", json!({})).await;
    assert_eq!(r.status, 401, "{}", r.text());
    assert_eq!(r.code(), "session.migration_pending");
    let r = app.call(&cookie, "session_status", json!({})).await;
    assert_eq!(r.code(), "session.migration_pending");
    // A current book simply opens; the session becomes a normal one.
    let r = app.call(&cookie, "migrate_book", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.json()["kind"], "opened", "{}", r.text());
    let r = app.call(&cookie, "book_overview", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.text());

    let cookie = pending(&app, dir.path(), &key);
    let r = app.call(&cookie, "lock", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.text());
    let r = app.call(&cookie, "migrate_book", json!({})).await;
    assert_eq!(r.code(), "session.locked");
}

#[tokio::test]
async fn migrate_book_without_pending_session_is_session_missing() {
    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "enc.kuducash", "Book");
    let app = TestApp::new(config(dir.path()));
    let r = app.api("migrate_book", json!({})).await;
    assert_eq!(r.status, 401, "{}", r.text());
    assert_eq!(r.code(), "session.missing");
    let normal = app.unlock("enc.kuducash", &key).await;
    let r = app.call(&normal, "migrate_book", json!({})).await;
    assert_eq!(r.status, 401, "{}", r.text());
    assert_eq!(r.code(), "session.missing");
}

#[tokio::test]
async fn cancel_migration_ends_pending_session() {
    let dir = tempfile::tempdir().unwrap();
    let key = encrypted_book(dir.path(), "enc.kuducash", "Book");
    let app = TestApp::new(config(dir.path()));
    let cookie = pending(&app, dir.path(), &key);
    let r = app.call(&cookie, "cancel_migration", json!({})).await;
    assert_eq!(r.status, 200, "{}", r.text());
    let r = app.call(&cookie, "migrate_book", json!({})).await;
    assert_eq!(r.status, 401);
    assert_eq!(r.code(), "session.locked");
    assert!(!app.state.library.is_open(&dir.path().join("enc.kuducash")));
}
