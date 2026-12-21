//! The price run operations (FEAT-PRICE-PROVIDERS 7.4), shared by both transports so they
//! hold no logic. A run waits for a slot and then for the network, so it must not occupy
//! the transport's thread pool in a way that blocks other calls: the transport runs it on
//! a blocking thread, and calls `cancel_price_run` on another.

use kuducash_app::library::{BookHandle, Library};
use kuducash_app::ports::BookFiles;
use kuducash_app::price_run::{RunId, RunScope};
use serde_json::Value;

use crate::dto::lifecycle::EmptyResponse;
use crate::dto::price_provider::{
    CancelPriceRunRequest, FetchPriceRequest, PriceOutcomeDto, TestPriceProviderRequest, TestRunDto,
};
use crate::error::ApiError;
use crate::operations::{parse_request, to_response};

/// What a transport hands to the price run operations.
pub struct PriceRunCall<'a, F: BookFiles> {
    pub library: &'a Library<F>,
    /// The book the operation runs on.
    pub handle: &'a BookHandle,
    /// The window label or web session that can cancel the run.
    pub owner: &'a str,
    /// What the 4 concurrent runs are counted per: the web session, or the open book.
    pub slot: &'a str,
}

/// The run a `fetch_price` or `test_price_provider` request names, for a transport that
/// must cancel it (a timeout) without parsing the request itself.
#[must_use]
pub fn run_id_of(request: &Value) -> Option<RunId> {
    let text = request.get("run_id")?.as_str()?;
    text.parse().ok().map(RunId)
}

/// Runs the price run operation `name`.
///
/// `fetch_price` and `test_price_provider` end with the error `price_run.cancelled` when
/// the run was cancelled or its book closed: there is no result.
pub fn price_run_call<F: BookFiles>(
    call: &PriceRunCall<'_, F>,
    name: &str,
    request: Value,
) -> Result<Value, ApiError> {
    let owner = call.owner;
    let slot = call.slot;
    match name {
        "fetch_price" => {
            let req: FetchPriceRequest = parse_request(request)?;
            let r = req.into_domain()?;
            let scope = RunScope {
                owner,
                slot,
                run_id: r.run,
            };
            let outcome = call.library.with_session(call.handle, |s| {
                s.fetch_price(scope, r.commodity, r.currency, r.date)
            })??;
            to_response(&PriceOutcomeDto::from(&outcome))
        }
        "test_price_provider" => {
            let req: TestPriceProviderRequest = parse_request(request)?;
            let (run_id, draft) = req.into_domain()?;
            let scope = RunScope {
                owner,
                slot,
                run_id,
            };
            let run = call
                .library
                .with_session(call.handle, |s| s.test_price_provider(scope, draft))??;
            to_response(&TestRunDto::from(&run))
        }
        "cancel_price_run" => {
            let req: CancelPriceRunRequest = parse_request(request)?;
            let id = req.run()?;
            // An unknown or finished run is ignored, and so is a cancel that arrives before
            // its run has registered.
            call.library.with_session(call.handle, |s| {
                if let Some(env) = s.price_env() {
                    env.runs.cancel(owner, id);
                }
            })?;
            to_response(&EmptyResponse {})
        }
        _ => Err(ApiError::unknown_operation()),
    }
}
