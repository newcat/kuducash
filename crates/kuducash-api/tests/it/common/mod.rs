//! A temporary plain book opened through the `Library`.
#![allow(dead_code)]

use std::sync::Arc;

use kuducash_app::library::{BookHandle, Library};
use kuducash_app::price_run::PriceEnv;
use kuducash_app::session::BookSession;
use kuducash_app::{Origin, RandomIds, SystemClock};
use kuducash_storage_sqlite::{
    Book, Encryption, NewBook, OpenOutcome, SqliteBookFiles, create_book,
};
use serde_json::{Value, json};
use tempfile::TempDir;

pub struct Fixture {
    pub _dir: TempDir,
    pub library: Library<SqliteBookFiles>,
    pub handle: BookHandle,
    pub eur: String,
}

impl Fixture {
    pub fn new() -> Fixture {
        Fixture::open(None)
    }

    /// A book whose library has a price environment (price providers).
    pub fn with_price_env(env: Arc<PriceEnv>) -> Fixture {
        Fixture::open(Some(env))
    }

    fn open(env: Option<Arc<PriceEnv>>) -> Fixture {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("Test.kuducash");
        let book = create_book(
            NewBook {
                path: &path,
                name: None,
                default_currency: "EUR",
                encryption: Encryption::None,
                origin: Origin::Desktop,
            },
            &SystemClock,
        )
        .unwrap();
        let eur = book.read(|r| r.commodities()).unwrap()[0].id().to_string();
        book.close().unwrap();
        let library = Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds));
        let library = match env {
            Some(env) => library.with_price_env(env),
            None => library,
        };
        let OpenOutcome::Opened(handle) = library.open(&path, None).unwrap() else {
            panic!("expected Opened");
        };
        Fixture {
            _dir: dir,
            library,
            handle,
            eur,
        }
    }

    pub fn call(
        &self,
        origin: Origin,
        name: &str,
        request: Value,
    ) -> Result<Value, kuducash_api::ApiError> {
        self.library
            .with_session(&self.handle, |s: &BookSession<Book>| {
                kuducash_api::call_book(s, origin, name, request)
            })
            .unwrap()
    }

    pub fn ok(&self, name: &str, request: Value) -> Value {
        match self.call(Origin::Desktop, name, request) {
            Ok(v) => v,
            Err(e) => panic!("{name}: {e:?}"),
        }
    }

    /// Creates an account and returns its id.
    pub fn account(&self, name: &str, class: &str) -> String {
        let r = self.ok(
            "create_account",
            json!({"draft": {
                "name": name, "class": class, "kind": null,
                "commodity": {"kind": "existing", "id": self.eur},
                "parent": null, "placeholder": false, "hidden": false,
                "code": null, "description": null, "notes": null
            }}),
        );
        r["value"]["id"].as_str().unwrap().to_owned()
    }

    pub fn draft(&self, from: &str, to: &str, amount: &str, neg: &str) -> Value {
        json!({
            "currency": self.eur, "post_date": "2026-03-01", "number": null,
            "description": "Bakery", "notes": null,
            "splits": [
                {"id": null, "account": from, "value": neg, "amount": neg, "memo": "",
                 "action": null, "reconcile": {"kind": "not_reconciled"}},
                {"id": null, "account": to, "value": amount, "amount": amount, "memo": "",
                 "action": null, "reconcile": {"kind": "not_reconciled"}}
            ]
        })
    }
}
