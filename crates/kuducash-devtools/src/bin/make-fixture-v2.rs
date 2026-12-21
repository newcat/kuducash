//! Builds the v2 fixture book: `make-fixture-v2 <path>`. Refuses to overwrite a file.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: make-fixture-v2 <path>");
        return ExitCode::FAILURE;
    };
    if path.exists() {
        eprintln!("{} exists; the fixture is never rebuilt", path.display());
        return ExitCode::FAILURE;
    }
    match kuducash_devtools::fixture::build_v2(&path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("failed: {}", e.code());
            ExitCode::FAILURE
        }
    }
}
