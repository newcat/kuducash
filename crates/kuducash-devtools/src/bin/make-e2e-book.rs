//! Builds the end-to-end test book: `make-e2e-book <path> --passphrase <passphrase>`.
//! Replaces an existing file: the book is throwaway test data.

use std::path::PathBuf;
use std::process::ExitCode;

use kuducash_storage_sqlite::Passphrase;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(path), Some(passphrase)) = (
        args.first()
            .filter(|a| !a.starts_with("--"))
            .map(PathBuf::from),
        args.iter()
            .position(|a| a == "--passphrase")
            .and_then(|i| args.get(i + 1)),
    ) else {
        eprintln!("usage: make-e2e-book <path> --passphrase <passphrase>");
        return ExitCode::FAILURE;
    };
    let Ok(passphrase) = Passphrase::new(passphrase) else {
        eprintln!("the passphrase must have 1 to 1,024 characters");
        return ExitCode::FAILURE;
    };
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty())
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        eprintln!("can't create {}: {e}", parent.display());
        return ExitCode::FAILURE;
    }
    for suffix in ["", "-wal", "-shm"] {
        let mut file = path.clone().into_os_string();
        file.push(suffix);
        // A missing file is the normal case.
        let _ = std::fs::remove_file(file);
    }
    match kuducash_devtools::e2e_book::build(&path, passphrase) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("failed: {}", e.code());
            ExitCode::FAILURE
        }
    }
}
