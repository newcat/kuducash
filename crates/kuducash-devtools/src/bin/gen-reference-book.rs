//! `gen-reference-book [--seed N] [--small] [--encrypted PASSPHRASE] <path>`: generates the
//! reference book of NFR-PERFORMANCE 1.1 (or a hundredth of it with `--small`).

use std::path::PathBuf;
use std::process::ExitCode;

use kuducash_devtools::refbook::{DEFAULT_SEED, Profile, generate};
use kuducash_storage_sqlite::{Encryption, Passphrase};

fn main() -> ExitCode {
    let mut seed = DEFAULT_SEED;
    let mut profile = Profile::reference();
    let mut encryption = Encryption::None;
    let mut path = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => match args.next().and_then(|s| s.parse().ok()) {
                Some(s) => seed = s,
                None => return usage(),
            },
            "--small" => profile = Profile::small(),
            "--encrypted" => match args.next().map(|p| Passphrase::new(&p)) {
                Some(Ok(p)) => encryption = Encryption::Passphrase(p),
                _ => return usage(),
            },
            _ if path.is_none() && !arg.starts_with("--") => path = Some(PathBuf::from(arg)),
            _ => return usage(),
        }
    }
    let Some(path) = path else { return usage() };
    match generate(&path, &profile, seed, encryption) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("failed: {}", e.code());
            ExitCode::FAILURE
        }
    }
}

fn usage() -> ExitCode {
    eprintln!("usage: gen-reference-book [--seed N] [--small] [--encrypted PASSPHRASE] <path>");
    ExitCode::FAILURE
}
