//! The Luau engine for price-provider scripts (DOM-PRICE-PROVIDER 3–5, ADR 0013).
//!
//! `LuauScripts` implements the `PriceScripts` port of `kuducash-app`. Every run gets a
//! fresh VM; nothing survives between runs.

mod contract;
mod decimal;
mod errors;
mod http;
mod json;
mod limits;
mod log;
mod vm;

use kuducash_app::price_run::ports::{PriceScripts, ScriptJob, ScriptRun, SyntaxError};

/// The script engine: Luau through `mlua`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LuauScripts;

impl LuauScripts {
    #[must_use]
    pub fn new() -> LuauScripts {
        LuauScripts
    }
}

impl PriceScripts for LuauScripts {
    fn check_syntax(&self, source: &str) -> Result<(), SyntaxError> {
        vm::check_syntax(source)
    }

    fn run(&self, job: ScriptJob<'_>) -> ScriptRun {
        vm::run(&job)
    }
}
