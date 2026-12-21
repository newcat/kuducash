//! The request and response types of the API. They mirror the application's types, with
//! the wire formats of `crate::wire`. Inputs convert with `TryFrom` and report the field
//! that doesn't fit; outputs convert with `From`.
//!
//! DTOs don't implement `Debug`: they carry user data (NFR-SECURITY 9.3).

pub mod account;
pub mod book;
pub mod catalog;
pub mod commodity;
pub mod entry;
pub mod history;
pub mod import;
pub mod lifecycle;
pub mod overview;
pub mod price;
pub mod price_provider;
pub mod protection;
pub mod reconcile;
pub mod register;
pub mod report;
pub mod requests;
pub mod search;
pub mod setup;
pub mod sidebar;
pub mod statement;
pub mod transaction;

use std::collections::BTreeMap;

use kuducash_app::history::Summary;
use kuducash_app::session::Committed;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::ApiError;
use crate::wire::IdText;

/// The result of a command and the `seq` of its history entry.
#[derive(Serialize, Deserialize, TS)]
pub struct CommittedDto<T> {
    pub value: T,
    pub seq: i64,
}

impl<T> CommittedDto<T> {
    pub fn map<A>(c: Committed<A>, f: impl FnOnce(A) -> T) -> CommittedDto<T> {
        CommittedDto {
            value: f(c.value),
            seq: c.seq,
        }
    }
}

/// A history summary: a message key and its parameters (DOM-HISTORY rule 14).
#[derive(Serialize, Deserialize, TS)]
pub struct SummaryDto {
    pub key: String,
    pub params: BTreeMap<String, String>,
}

impl From<Summary> for SummaryDto {
    fn from(s: Summary) -> Self {
        SummaryDto {
            key: s.key,
            params: s.params,
        }
    }
}

/// Parses an id field into a domain id type.
pub(crate) fn id<T>(text: &IdText, field: &str, make: fn(uuid::Uuid) -> T) -> Result<T, ApiError> {
    text.parse(field).map(make)
}
