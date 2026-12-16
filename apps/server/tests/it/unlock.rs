//! Web-mode unlocking (ADR 0010, NFR-SECURITY 4, DOM-BOOK rule 22, DOM-HISTORY rule 12).

use crate::common;

use common::{TestApp, config, encrypted_book, page, plain_book, recovery, transaction};
use serde_json::json;

#[tokio::test]
async fn nfr_security_ac9_unlock_sets_a_session_cookie_without_key_material() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "Haushalt");
    let app = TestApp::new(config(books.path()));
    let r = app.api("unlock", recovery("enc.kuducash", &key)).await;
    assert_eq!(r.status, 200, "{}", r.text());
    let body = r.json();
    assert_eq!(body["kind"], "unlocked");
    assert_eq!(body["book"]["name"], "Haushalt");
    assert_eq!(body["book"]["encrypted"], true);
    let set = r.header("set-cookie");
    assert!(set.starts_with("kuducash_session="), "{set}");
    for part in ["HttpOnly", "SameSite=Strict", "Path=/"] {
        assert!(set.contains(part), "{set}");
    }
    for absent in ["Expires", "Max-Age", "Secure"] {
        assert!(!set.contains(absent), "{set}");
    }
    let value = r.session_cookie();
    assert_eq!(value.len(), 64);
    assert!(value.bytes().all(|b| b.is_ascii_hexdigit()));
    let ungrouped = key.replace('-', "");
    assert!(!set.contains(&key) && !set.contains(&ungrouped));
    assert!(!r.text().contains(&ungrouped));
}

#[tokio::test]
async fn wrong_key_is_wrong_key() {
    let books = tempfile::tempdir().unwrap();
    encrypted_book(books.path(), "enc.kuducash", "A");
    let other = encrypted_book(books.path(), "other.kuducash", "B");
    let app = TestApp::new(config(books.path()));
    let r = app.api("unlock", recovery("enc.kuducash", &other)).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["kind"], "wrong_key");
    assert_eq!(r.header("set-cookie"), "");
    let typo = app.api("unlock", recovery("enc.kuducash", "0000")).await;
    assert_eq!(typo.status, 422);
    assert_eq!(typo.code(), "recovery_key.length");
    let missing = app
        .api("unlock", recovery("missing.kuducash", &other))
        .await;
    assert_eq!(missing.json()["kind"], "not_found");
}

#[tokio::test]
async fn dom_book_ac16_list_books_over_http() {
    let books = tempfile::tempdir().unwrap();
    encrypted_book(books.path(), "enc.kuducash", "Secret Name");
    plain_book(books.path(), "plain.kuducash");
    let app = TestApp::new(config(books.path()));
    let r = app.api("list_books", json!({})).await;
    assert_eq!(r.status, 200);
    assert_eq!(
        r.json(),
        json!({"books": [
            {"file_name": "enc.kuducash", "status": "unlockable"},
            {"file_name": "plain.kuducash", "status": "unencrypted"}
        ]})
    );
    assert!(!r.text().contains("Secret Name"));
}

#[tokio::test]
async fn nfr_security_ac23_hidden_book_list() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let mut c = config(books.path());
    c.show_book_list = false;
    let app = TestApp::new(c);
    let r = app.api("list_books", json!({})).await;
    assert_eq!(r.status, 403);
    assert_eq!(r.code(), "web.book_list_hidden");
    assert!(!r.text().contains("enc.kuducash"));
    assert_eq!(
        app.api("server_info", json!({})).await.json()["show_book_list"],
        false
    );
    app.unlock("enc.kuducash", &key).await;
}

#[tokio::test]
async fn unencrypted_book_cannot_be_unlocked() {
    let books = tempfile::tempdir().unwrap();
    plain_book(books.path(), "plain.kuducash");
    let app = TestApp::new(config(books.path()));
    let r = app
        .api(
            "unlock",
            json!({"file_name": "plain.kuducash", "key": {"kind": "passphrase", "passphrase": "x"}}),
        )
        .await;
    assert_eq!(r.json()["kind"], "unencrypted");
    assert!(
        !app.state
            .library
            .is_open(&books.path().join("plain.kuducash"))
    );
}

#[tokio::test]
async fn bad_file_names_open_nothing() {
    let outer = tempfile::tempdir().unwrap();
    let books = outer.path().join("books");
    std::fs::create_dir(&books).unwrap();
    let key = encrypted_book(outer.path(), "outside.kuducash", "Outside");
    #[cfg(unix)]
    std::os::unix::fs::symlink(
        outer.path().join("outside.kuducash"),
        books.join("link.kuducash"),
    )
    .unwrap();
    let app = TestApp::new(config(&books));
    for bad in [
        "../outside.kuducash",
        "sub/x.kuducash",
        "/etc/x.kuducash",
        "x.kuducash\u{0}",
        "x.txt",
        "..",
        "",
        // The link exists only where the test can make one (above).
        #[cfg(unix)]
        "link.kuducash",
    ] {
        let r = app.api("unlock", recovery(bad, &key)).await;
        assert_eq!(r.status, 400, "{bad:?}: {}", r.text());
        assert_eq!(r.code(), "web.bad_file_name", "{bad:?}");
    }
    assert!(
        !app.state
            .library
            .is_open(&outer.path().join("outside.kuducash"))
    );
}

#[tokio::test]
async fn dom_history_ac15_two_tabs_share_one_history() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let tab = app.unlock("enc.kuducash", &key).await;
    let (from, to, eur) = app.accounts(&tab).await;
    let created = app
        .call(
            &tab,
            "create_transaction",
            json!({"draft": transaction(&from, &to, &eur, "Tab 1", "5")}),
        )
        .await;
    assert_eq!(created.status, 200, "{}", created.text());
    // The second tab shares the cookie.
    assert_eq!(app.call(&tab, "undo", json!({})).await.status, 200);
    assert_eq!(
        app.call(&tab, "register_page", page(&from)).await.json()["total"],
        0
    );

    // A second device has its own session on the same book, and the same history.
    let phone = app.unlock("enc.kuducash", &key).await;
    assert_ne!(phone, tab);
    app.call(
        &tab,
        "create_transaction",
        json!({"draft": transaction(&from, &to, &eur, "Laptop", "7")}),
    )
    .await;
    let undone = app.call(&phone, "undo", json!({})).await;
    assert_eq!(undone.status, 200, "{}", undone.text());
    assert_eq!(
        app.call(&tab, "register_page", page(&from)).await.json()["total"],
        0
    );
}

#[tokio::test]
async fn unlocking_again_ends_the_previous_session_of_this_browser() {
    let books = tempfile::tempdir().unwrap();
    let a_key = encrypted_book(books.path(), "a.kuducash", "A");
    let b_key = encrypted_book(books.path(), "b.kuducash", "B");
    let app = TestApp::new(config(books.path()));
    let a = app.unlock("a.kuducash", &a_key).await;
    let r = app
        .api_with(
            "unlock",
            recovery("b.kuducash", &b_key),
            &[("cookie", &format!("kuducash_session={a}"))],
        )
        .await;
    assert_eq!(r.json()["kind"], "unlocked", "{}", r.text());
    assert_eq!(
        app.call(&a, "peek_undo", json!({})).await.code(),
        "session.locked"
    );
    assert!(
        !app.state.library.is_open(&books.path().join("a.kuducash")),
        "book A's key is gone"
    );
    // A failed unlock doesn't end the session.
    let b = r.session_cookie();
    let wrong = app
        .api_with(
            "unlock",
            recovery("a.kuducash", &b_key),
            &[("cookie", &format!("kuducash_session={b}"))],
        )
        .await;
    assert_eq!(wrong.json()["kind"], "wrong_key");
    assert_eq!(app.call(&b, "peek_undo", json!({})).await.status, 200);
}

#[tokio::test]
async fn feat_history_item_history_over_http() {
    let books = tempfile::tempdir().unwrap();
    let key = encrypted_book(books.path(), "enc.kuducash", "A");
    let app = TestApp::new(config(books.path()));
    let cookie = app.unlock("enc.kuducash", &key).await;
    let (from, to, eur) = app.accounts(&cookie).await;
    let created = app
        .call(
            &cookie,
            "create_transaction",
            json!({"draft": transaction(&from, &to, &eur, "REWE Markt", "42.50")}),
        )
        .await;
    assert_eq!(created.status, 200, "{}", created.text());
    let id = created.json()["value"]["id"].as_str().unwrap().to_owned();
    let item = app
        .call(
            &cookie,
            "history_item",
            json!({"entity": {"kind": "transaction", "id": id}, "before_seq": null, "limit": 100, "sign": "plain"}),
        )
        .await;
    assert_eq!(item.status, 200, "{}", item.text());
    assert_eq!(item.json()["entries"].as_array().unwrap().len(), 1);
    assert_eq!(
        item.json()["entries"][0]["changes"][0]["after_shown"][1]["amount"],
        "42.50"
    );
}
