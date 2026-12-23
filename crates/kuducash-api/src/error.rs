//! The API's one error type. It carries a stable code and parameters that are ids,
//! counts, indexes, versions or seconds, never user data (NFR-SECURITY 9).

use std::collections::BTreeMap;

use kuducash_app::AppError;
use kuducash_domain::price_provider::ProviderError;
use kuducash_domain::transaction::TransactionError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// An error as the UI receives it; the UI translates `code`.
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    pub code: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<ApiError>,
}

/// What kind of failure an error is; each transport maps it to its own status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    BadRequest,
    UnknownOperation,
    Session,
    Forbidden,
    App,
    RateLimited,
    Busy,
    /// A price run that ended without a result because it was cancelled; the UI drops
    /// it silently.
    Cancelled,
    Internal,
}

impl ApiError {
    #[must_use]
    pub fn new(code: &str) -> ApiError {
        ApiError {
            code: code.to_owned(),
            params: BTreeMap::new(),
            details: Vec::new(),
        }
    }

    #[must_use]
    pub fn with(mut self, key: &str, value: impl Into<String>) -> ApiError {
        self.params.insert(key.to_owned(), value.into());
        self
    }

    /// The request isn't valid JSON for the operation.
    #[must_use]
    pub fn bad_request() -> ApiError {
        ApiError::new("api.bad_request")
    }

    /// A field doesn't hold a valid value; only the field's name is reported.
    #[must_use]
    pub fn bad_field(field: &str) -> ApiError {
        ApiError::bad_request().with("field", field)
    }

    #[must_use]
    pub fn unknown_operation() -> ApiError {
        ApiError::new("api.unknown_operation")
    }

    /// Chosen by the code's prefix.
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        let code = self.code.as_str();
        match code {
            "api.bad_request" | "web.bad_file_name" => ErrorKind::BadRequest,
            "api.unknown_operation" => ErrorKind::UnknownOperation,
            "api.csrf" | "unlock.insecure_http" | "web.book_list_hidden" => ErrorKind::Forbidden,
            "unlock.too_many_attempts" => ErrorKind::RateLimited,
            "unlock.busy" | "import.busy" | "api.timeout" => ErrorKind::Busy,
            "app.random_source" => ErrorKind::Internal,
            "price_run.cancelled" => ErrorKind::Cancelled,
            // Storage outcomes the user can act on, not faults.
            "storage.rewrite_cancelled"
            | "storage.rewrite_verify_failed"
            | "storage.folder_not_writable"
            | "storage.already_exists" => ErrorKind::App,
            _ if code.starts_with("session.") => ErrorKind::Session,
            _ if code.starts_with("storage.") => ErrorKind::Internal,
            _ => ErrorKind::App,
        }
    }
}

impl From<AppError> for ApiError {
    fn from(e: AppError) -> ApiError {
        let base = ApiError::new(e.code());
        match e {
            AppError::Transaction(violations) => ApiError {
                details: violations.iter().map(transaction_detail).collect(),
                ..base
            },
            AppError::Price(violations) => ApiError {
                details: violations.iter().map(|v| ApiError::new(v.code())).collect(),
                ..base
            },
            AppError::Provider(e) => provider_error(&e, base),
            AppError::NotFound { entity } => base.with("entity", entity.as_text()),
            // The child's id, not its name: names are user data (M6b ledger, Task 3).
            AppError::ChildNameTaken { child } => base.with("account", child.to_string()),
            // The account's id, not its name, as above.
            AppError::StatementNeedsPlaces { account } => base.with("account", account.to_string()),
            AppError::PriceCountChanged { count } => base.with("count", count.to_string()),
            // A byte count; the UI formats it (FEAT-BOOK-ENCRYPTION 7.1.1).
            AppError::NotEnoughSpace { missing } => base.with("size", missing.to_string()),
            AppError::Batch { index, error } => ApiError {
                details: vec![ApiError::from(*error)],
                ..base.with("index", index.to_string())
            },
            _ => base,
        }
    }
}

/// One violation, with the split's index or the field's name where it has one. The
/// imbalance amount is user data and isn't included.
fn transaction_detail(v: &TransactionError) -> ApiError {
    let base = ApiError::new(v.code());
    match v {
        TransactionError::UnknownAccount { split }
        | TransactionError::DuplicateSplitId { split }
        | TransactionError::PlaceholderAccount { split }
        | TransactionError::AmountNotEqualValue { split }
        | TransactionError::InconsistentSigns { split }
        | TransactionError::ValuePrecision { split }
        | TransactionError::AmountPrecision { split } => base.with("split", split.to_string()),
        TransactionError::FieldTooLong { field } => base.with("field", *field),
        _ => base,
    }
}

/// A provider or lookup error, with the index of the host or parameter that is wrong.
fn provider_error(e: &ProviderError, base: ApiError) -> ApiError {
    match e {
        ProviderError::InvalidHost { index }
        | ProviderError::HostIsAddress { index }
        | ProviderError::InvalidParamKey { index }
        | ProviderError::InvalidParamValue { index }
        | ProviderError::DuplicateParamKey { index } => base.with("index", index.to_string()),
        _ => base,
    }
}
