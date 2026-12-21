//! Running a provider for one commodity: `fetch_price` with the saved provider and lookup,
//! and `test_price_provider` with a draft (DOM-PRICE-PROVIDER 3, 4, 6; FEAT-PRICE-PROVIDERS
//! 7.4). A run never writes to the book and never holds its writer.

use jiff::civil::Date;
use kuducash_domain::book::StaleThresholds;
use kuducash_domain::ids::{BookId, CommodityId, PriceProviderId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price_provider::{
    AllowedHosts, FetchedPrice, Isin, PriceLookup, ProviderParams, ProviderSource, ResultField,
    ResultReason, check_request_date, validate_result, version_hash,
};

use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, StoreRead};
use crate::price_run::PriceEnv;
use crate::price_run::ports::{
    Limit, RequestRecord, ScriptCommodity, ScriptEnd, ScriptJob, ScriptRun,
};
use crate::price_run::runs::RunId;
use crate::session::BookSession;

/// What running a provider for one commodity yields (DOM-PRICE-PROVIDER 3.6). A cancelled
/// run has no outcome: it is `Err(AppError::RunCancelled)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriceOutcome {
    Fetched(FetchedPrice),
    NoProvider,
    NeedsApproval,
    InvalidRequest {
        date: Date,
    },
    ScriptError {
        message: String,
        line: Option<u32>,
    },
    InvalidResult {
        field: ResultField,
        reason: ResultReason,
    },
    NetworkError {
        host: String,
        reason: String,
    },
    TimedOut,
    LimitExceeded(Limit),
}

/// Who runs and where it waits: `owner` names the caller for cancellation (a web session
/// or a desktop window), `slot` the 4 runs it shares (a web session or an open book).
#[derive(Debug, Clone, Copy)]
pub struct RunScope<'a> {
    pub owner: &'a str,
    pub slot: &'a str,
    pub run_id: RunId,
}

/// A test run's outcome, its `log` output and its requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRun {
    pub outcome: PriceOutcome,
    pub log: String,
    pub requests: Vec<RequestRecord>,
}

/// A provider and lookup as the editor holds them, not yet saved. `provider` is the saved
/// provider being edited, if any; it must be approved on this device.
#[derive(Clone, PartialEq, Eq)]
pub struct TestDraft {
    pub provider: Option<PriceProviderId>,
    pub source: String,
    pub allowed_hosts: Vec<String>,
    pub commodity: CommodityId,
    pub isin: Option<String>,
    pub params: Vec<(String, String)>,
    pub currency: CommodityId,
    pub date: Date,
}

// Sources and lookup values are never logged (NFR-SECURITY 9).
impl std::fmt::Debug for TestDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestDraft")
            .field("provider", &self.provider)
            .field("commodity", &self.commodity)
            .field("currency", &self.currency)
            .field("date", &self.date)
            .finish_non_exhaustive()
    }
}

impl<S: BookStore> BookSession<S> {
    /// Runs the commodity's saved provider for (`currency`, `date`). `Err(RunCancelled)`
    /// means the run was cancelled or its book closed: there is no result.
    pub fn fetch_price(
        &self,
        scope: RunScope<'_>,
        commodity: CommodityId,
        currency: CommodityId,
        date: Date,
    ) -> Result<PriceOutcome, AppError> {
        let env = self.approvals_env()?;
        // 1. The request date, before anything else (DOM-PRICE-PROVIDER 3.3).
        if check_request_date(date, self.clock().now()).is_err() {
            return Ok(PriceOutcome::InvalidRequest { date });
        }
        // 2. The commodity, its provider and the book's thresholds, in one read.
        let (provider, ctx) = self.store().read(|r| {
            let ctx = RunContext::read(r, commodity, currency)?;
            let id = ctx
                .commodity
                .lookup()
                .provider
                .ok_or(AppError::NoPriceLookup)?;
            Ok((r.price_provider(id)?, ctx))
        })?;
        // A dangling reference: the provider was deleted (DOM-PRICE-PROVIDER 3).
        let Some(provider) = provider else {
            return Ok(PriceOutcome::NoProvider);
        };
        // 3. Approval on this device (DOM-PRICE-PROVIDER 6). Nothing runs without it.
        let hash = version_hash(&provider.source, &provider.allowed_hosts);
        if !env.approvals.is_approved(ctx.book, provider.id, &hash) {
            return Ok(PriceOutcome::NeedsApproval);
        }
        let script_commodity = script_commodity(&ctx.commodity);
        let run = self.run_script(
            env,
            scope,
            &ctx,
            provider.source.as_str(),
            &provider.allowed_hosts,
            script_commodity,
            date,
        )?;
        ctx.outcome(run.end, date)
    }

    /// Runs a draft provider for one commodity, with the draft's lookup values. With a
    /// provider id, that provider as saved must be approved on this device; a new script
    /// needs no approval (FEAT-PRICE-PROVIDERS 7.4).
    pub fn test_price_provider(
        &self,
        scope: RunScope<'_>,
        draft: TestDraft,
    ) -> Result<TestRun, AppError> {
        let env = self.approvals_env()?;
        let source = ProviderSource::new(draft.source)?;
        let allowed_hosts = AllowedHosts::new(draft.allowed_hosts)?;
        let isin = draft.isin.as_deref().map(Isin::parse).transpose()?;
        let params = ProviderParams::new(draft.params)?;
        if check_request_date(draft.date, self.clock().now()).is_err() {
            return Ok(TestRun::without_run(PriceOutcome::InvalidRequest {
                date: draft.date,
            }));
        }
        let (ctx, saved) = self.store().read(|r| {
            let ctx = RunContext::read(r, draft.commodity, draft.currency)?;
            let saved = match draft.provider {
                Some(id) => Some(r.price_provider(id)?.ok_or(AppError::ProviderNotFound)?),
                None => None,
            };
            Ok((ctx, saved))
        })?;
        if let Some(saved) = saved {
            let hash = version_hash(&saved.source, &saved.allowed_hosts);
            if !env.approvals.is_approved(ctx.book, saved.id, &hash) {
                return Ok(TestRun::without_run(PriceOutcome::NeedsApproval));
            }
        }
        // The draft's lookup, checked as `set_price_lookup` would (an ISIN on a currency).
        let lookup = PriceLookup {
            isin,
            provider: None,
            params,
        };
        let with_draft = ctx.commodity.clone().with_lookup(lookup)?;
        let run = self.run_script(
            env,
            scope,
            &ctx,
            source.as_str(),
            &allowed_hosts,
            script_commodity(&with_draft),
            draft.date,
        )?;
        Ok(TestRun {
            outcome: ctx.outcome(run.end, draft.date)?,
            log: run.log,
            requests: run.requests,
        })
    }

    /// Waits for a slot, then runs the script. The book's writer isn't held: only the
    /// slot is. A cancelled run has no result, whatever the script returned.
    #[allow(clippy::too_many_arguments)]
    fn run_script(
        &self,
        env: &PriceEnv,
        scope: RunScope<'_>,
        ctx: &RunContext,
        source: &str,
        allowed_hosts: &AllowedHosts,
        commodity: ScriptCommodity,
        date: Date,
    ) -> Result<ScriptRun, AppError> {
        // 4. The only place that waits.
        let guard = env
            .runs
            .start(scope.owner, scope.slot, ctx.book, scope.run_id)?;
        // Cancelled between getting the slot and starting: the script never runs.
        if guard.cancel().is_cancelled() {
            return Err(AppError::RunCancelled);
        }
        // 5. The script.
        // A panic in the engine ends this one run (the guard frees its slot on the way
        // out); the payload may quote script text, so it is dropped unread.
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            env.scripts.run(ScriptJob {
                source,
                allowed_hosts,
                commodity,
                currency: ctx.currency_code.clone(),
                date,
                monotonic: env.monotonic.clone(),
                http: env.http.as_ref(),
                cancel: guard.cancel(),
            })
        }))
        .unwrap_or_else(|_| {
            ScriptRun::ended(ScriptEnd::ScriptError {
                message: "The price provider stopped unexpectedly.".to_owned(),
                line: None,
            })
        });
        if guard.cancel().is_cancelled() {
            return Err(AppError::RunCancelled);
        }
        Ok(run)
    }
}

/// What a run reads from the book before it starts.
struct RunContext {
    book: BookId,
    commodity: Commodity,
    currency_code: String,
    stale: StaleThresholds,
}

impl RunContext {
    fn read(
        r: &dyn StoreRead,
        commodity: CommodityId,
        currency: CommodityId,
    ) -> Result<RunContext, AppError> {
        let commodities = r.commodities()?;
        let find = |id| {
            commodities
                .iter()
                .find(|c| c.id() == id)
                .cloned()
                .ok_or(AppError::NotFound {
                    entity: EntityType::Commodity,
                })
        };
        let target = find(commodity)?;
        let currency = find(currency)?;
        if !currency.is_currency() {
            return Err(AppError::InvalidRequest {
                code: "price_run.not_a_currency",
            });
        }
        Ok(RunContext {
            book: r.book_meta()?.book_id,
            commodity: target,
            currency_code: currency.symbol().to_owned(),
            stale: r.settings()?.stale,
        })
    }

    /// The outcome of a script run (step 6). A returned table is checked against
    /// DOM-PRICE-PROVIDER 3.4 with the thresholds read before the run; a cancelled run
    /// has none.
    fn outcome(&self, end: ScriptEnd, date: Date) -> Result<PriceOutcome, AppError> {
        Ok(match end {
            ScriptEnd::Returned(raw) => {
                match validate_result(&raw, &self.commodity, date, &self.stale) {
                    Ok(fetched) => PriceOutcome::Fetched(fetched),
                    Err((field, reason)) => PriceOutcome::InvalidResult { field, reason },
                }
            }
            ScriptEnd::ScriptError { message, line } => PriceOutcome::ScriptError { message, line },
            ScriptEnd::NetworkError { host, reason } => PriceOutcome::NetworkError { host, reason },
            ScriptEnd::TimedOut => PriceOutcome::TimedOut,
            ScriptEnd::LimitExceeded(limit) => PriceOutcome::LimitExceeded(limit),
            ScriptEnd::Cancelled => return Err(AppError::RunCancelled),
        })
    }
}

impl TestRun {
    fn without_run(outcome: PriceOutcome) -> TestRun {
        TestRun {
            outcome,
            log: String::new(),
            requests: Vec::new(),
        }
    }
}

fn script_commodity(c: &Commodity) -> ScriptCommodity {
    let lookup = c.lookup();
    ScriptCommodity {
        namespace: c.namespace().as_str().to_owned(),
        symbol: c.symbol().to_owned(),
        name: c.name().to_owned(),
        isin: lookup.isin.as_ref().map(|i| i.as_str().to_owned()),
        params: lookup.params.as_slice().to_vec(),
    }
}
