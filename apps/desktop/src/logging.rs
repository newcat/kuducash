//! Desktop logs: JSON lines in the app's log folder at `info`, rotated at 10 MiB, five
//! files kept (NFR-SECURITY 9.4). Like the server, nothing from bodies or DTOs is logged.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing_subscriber::EnvFilter;

/// A log file that moves `name` to `name.1` (and `.1` to `.2` …) when it would grow past
/// `limit`, keeping `keep` files in all.
pub struct RotatingFile {
    dir: PathBuf,
    name: String,
    limit: u64,
    keep: usize,
    file: File,
    size: u64,
}

impl RotatingFile {
    pub fn new(dir: &Path, name: &str, limit: u64, keep: usize) -> io::Result<RotatingFile> {
        fs::create_dir_all(dir)?;
        let path = dir.join(name);
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let size = file.metadata()?.len();
        Ok(RotatingFile {
            dir: dir.to_owned(),
            name: name.to_owned(),
            limit,
            keep: keep.max(1),
            file,
            size,
        })
    }

    fn numbered(&self, n: usize) -> PathBuf {
        if n == 0 {
            self.dir.join(&self.name)
        } else {
            self.dir.join(format!("{}.{n}", self.name))
        }
    }

    fn rotate(&mut self) -> io::Result<()> {
        let oldest = self.numbered(self.keep - 1);
        if oldest.exists() {
            fs::remove_file(&oldest)?;
        }
        for n in (0..self.keep - 1).rev() {
            let from = self.numbered(n);
            if from.exists() {
                fs::rename(&from, self.numbered(n + 1))?;
            }
        }
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.numbered(0))?;
        self.size = 0;
        Ok(())
    }
}

impl Write for RotatingFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.size > 0 && self.size + buf.len() as u64 > self.limit {
            self.rotate()?;
        }
        let n = self.file.write(buf)?;
        self.size += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// `info`, and nothing below `warn` from the HTTP stack.
const DEFAULT_FILTER: &str = "info,reqwest=warn,hyper=warn,hyper_util=warn,rustls=warn";

/// Logs to `dir/kuducash.log` at `info` unless `RUST_LOG` says otherwise.
pub fn init(dir: &Path) {
    let Ok(file) = RotatingFile::new(dir, "kuducash.log", 10 * 1024 * 1024, 5) else {
        return;
    };
    // The HTTP client's crates log hosts and addresses at debug; price runs reach
    // arbitrary hosts, so those stay off unless `RUST_LOG` asks for them.
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));
    let _ = tracing_subscriber::fmt()
        .json()
        .with_env_filter(filter)
        .with_writer(Mutex::new(file))
        .with_current_span(false)
        .try_init();
}

/// A panic is logged with its location and a code, nothing else (NFR-SECURITY 9.5).
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        tracing::error!(code = "panic", location = %location, "panic");
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_file_keeps_five() {
        let dir = tempfile::tempdir().unwrap();
        let mut f = RotatingFile::new(dir.path(), "kuducash.log", 100, 5).unwrap();
        for _ in 0..70 {
            f.write_all(&[b'x'; 10]).unwrap();
        }
        for n in 1..=4 {
            let p = dir.path().join(format!("kuducash.log.{n}"));
            assert!(p.exists(), "{}", p.display());
            assert_eq!(fs::metadata(&p).unwrap().len(), 100);
        }
        assert!(dir.path().join("kuducash.log").exists());
        assert!(!dir.path().join("kuducash.log.5").exists());
    }
}
