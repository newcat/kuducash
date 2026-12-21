//! Builds a fixture book with the current schema: `make-fixture-v1 <path>`. Refuses to
//! overwrite a file. It can't rebuild the v1 fixture any more (the current schema is v2);
//! `tests/fixtures/books/v1.kuducash` is frozen and never rebuilt. Kept only for history.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: make-fixture-v1 <path>");
        return ExitCode::FAILURE;
    };
    if path.exists() {
        eprintln!("{} exists; the fixture is never rebuilt", path.display());
        return ExitCode::FAILURE;
    }
    match kuducash_devtools::fixture::build_v1(&path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("failed: {}", e.code());
            ExitCode::FAILURE
        }
    }
}
