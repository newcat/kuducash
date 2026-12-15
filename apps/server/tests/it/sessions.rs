//! Web sessions: timeouts, limits and locking (NFR-SECURITY 3.2 and 4).

use crate::common;

use common::{TestApp, config, encrypted_book, page, transaction};
use jiff::SignedDuration;
use serde_json::json;

fn minutes(n: i64) -> SignedDuration {
    SignedDuration::from_mins(n)
}

#[tokio::test]
async fn nfr_security_ac7_idle_and_maximum_age() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let path = books.path().join("enc.kuducash");
    let app = TestApp::new(config(books.path()));

    let s = app.unlock("enc.kuducash", &key).await;
    app.clock.advance(minutes(14));
    let status = app.call(&s, "session_status", json!({})).await;
    assert_eq!(status.status, 200, "{}", status.text());
    assert_eq!(status.json()["idle_seconds_left"], 60);
    assert_eq!(status.json()["max_seconds_left"], 46 * 60);
    // A tab that didn't unlock itself learns which book to name on its unlock screen.
    assert_eq!(status.json()["file_name"], "enc.kuducash");
    app.clock.advance(minutes(1));
    let locked = app.call(&s, "peek_undo", json!({})).await;
    assert_eq!(locked.status, 401);
    assert_eq!(locked.code(), "session.idle");
    assert!(!app.state.library.is_open(&path), "the key is wiped");

    // Activity restarts the idle timer.
    let s = app.unlock("enc.kuducash", &key).await;
    app.clock.advance(minutes(14));
    assert_eq!(app.call(&s, "session_touch", json!({})).await.status, 200);
    app.clock.advance(minutes(14));
    assert_eq!(app.call(&s, "peek_undo", json!({})).await.status, 200);

    // After an hour the session ends whatever the activity.
    let s = app.unlock("enc.kuducash", &key).await;
    for _ in 0..5 {
        app.clock.advance(minutes(10));
        assert_eq!(app.call(&s, "peek_undo", json!({})).await.status, 200);
    }
    app.clock.advance(minutes(10));
    assert_eq!(
        app.call(&s, "peek_undo", json!({})).await.code(),
        "session.max_age"
    );
}

#[tokio::test]
async fn expired_sessions_are_swept_without_a_request() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let path = books.path().join("enc.kuducash");
    let app = TestApp::new(config(books.path()));
    app.unlock("enc.kuducash", &key).await;
    app.clock.advance(minutes(16));
    app.state.sweep().await;
    assert!(!app.state.library.is_open(&path));
}

#[tokio::test]
async fn background_requests_do_not_count_as_activity() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let s = app.unlock("enc.kuducash", &key).await;
    app.clock.advance(minutes(10));
    let bg = app
        .api_with(
            "peek_undo",
            json!({}),
            &[
                ("cookie", &format!("kuducash_session={s}")),
                ("x-kuducash-background", "1"),
            ],
        )
        .await;
    assert_eq!(bg.status, 200);
    app.clock.advance(minutes(5));
    assert_eq!(
        app.call(&s, "peek_undo", json!({})).await.code(),
        "session.idle"
    );
}

#[tokio::test]
async fn nfr_security_ac10_sixth_session_evicts_the_oldest() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let mut cookies = Vec::new();
    for _ in 0..5 {
        cookies.push(app.unlock("enc.kuducash", &key).await);
        app.clock.advance(SignedDuration::from_secs(1));
    }
    for c in &cookies {
        assert_eq!(app.call(c, "peek_undo", json!({})).await.status, 200);
    }
    let sixth = app.unlock("enc.kuducash", &key).await;
    assert_eq!(
        app.call(&cookies[0], "peek_undo", json!({})).await.code(),
        "session.locked_elsewhere"
    );
    for c in cookies[1..].iter().chain([&sixth]) {
        assert_eq!(app.call(c, "peek_undo", json!({})).await.status, 200);
    }
}

#[tokio::test]
async fn nfr_security_ac10_lock_everywhere_ends_all_and_wipes_the_key() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let other = encrypted_book(books.path(), "other.kuducash", "B");
    let path = books.path().join("enc.kuducash");
    let app = TestApp::new(config(books.path()));
    let a = app.unlock("enc.kuducash", &key).await;
    let b = app.unlock("enc.kuducash", &key).await;
    assert_eq!(app.call(&a, "lock_everywhere", json!({})).await.status, 200);
    assert_eq!(
        app.call(&a, "peek_undo", json!({})).await.code(),
        "session.locked"
    );
    assert_eq!(
        app.call(&b, "peek_undo", json!({})).await.code(),
        "session.locked_elsewhere"
    );
    assert!(!app.state.library.is_open(&path));
    // The book was closed: a wrong key is checked against the file again.
    let wrong = app
        .api("unlock", common::recovery("enc.kuducash", &other))
        .await;
    assert_eq!(wrong.json()["kind"], "wrong_key");
    app.unlock("enc.kuducash", &key).await;
}

#[tokio::test]
async fn lock_ends_only_this_session() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let path = books.path().join("enc.kuducash");
    let app = TestApp::new(config(books.path()));
    let a = app.unlock("enc.kuducash", &key).await;
    let b = app.unlock("enc.kuducash", &key).await;
    let locked = app.call(&a, "lock", json!({})).await;
    assert_eq!(locked.status, 200);
    assert!(locked.header("set-cookie").contains("Max-Age=0"));
    assert_eq!(
        app.call(&a, "peek_undo", json!({})).await.code(),
        "session.locked"
    );
    assert_eq!(app.call(&b, "peek_undo", json!({})).await.status, 200);
    assert!(app.state.library.is_open(&path));
    app.call(&b, "lock", json!({})).await;
    assert!(
        !app.state.library.is_open(&path),
        "the last session took the key with it"
    );
}

#[tokio::test]
async fn unknown_cookie_reports_a_restart() {
    let books = tempfile::tempdir().unwrap();
    let app = TestApp::new(config(books.path()));
    let r = app.call(&"ab".repeat(32), "peek_undo", json!({})).await;
    assert_eq!(r.status, 401);
    assert_eq!(r.code(), "session.unknown");
    assert_eq!(
        app.api("peek_undo", json!({})).await.code(),
        "session.missing"
    );
}

#[tokio::test]
async fn lock_everywhere_during_a_command() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = std::sync::Arc::new(TestApp::new(config(books.path())));
    let a = app.unlock("enc.kuducash", &key).await;
    let b = app.unlock("enc.kuducash", &key).await;
    let (from, to, eur) = app.accounts(&a).await;
    let drafts: Vec<_> = (0..300)
        .map(|i| transaction(&from, &to, &eur, &format!("T{i}"), "1"))
        .collect();
    let bulk = {
        let (app, a) = (app.clone(), a.clone());
        tokio::spawn(async move {
            app.call(&a, "create_transactions", json!({"drafts": drafts}))
                .await
                .status
        })
    };
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    assert_eq!(app.call(&b, "lock_everywhere", json!({})).await.status, 200);
    let status = bulk.await.unwrap();
    assert!(status == 200 || status == 401, "{status}");
    let c = app.unlock("enc.kuducash", &key).await;
    let total = app.call(&c, "register_page", page(&from)).await.json()["total"]
        .as_u64()
        .unwrap();
    assert!(total == 0 || total == 300, "all or nothing: {total}");
    assert_eq!(total == 300, status == 200);
}
