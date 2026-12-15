//! The journal of imports being written (FEAT-IMPORT-GNUCASH 12.2, AC22): each temporary
//! file is listed before it is created and unlisted after it was renamed or removed, so
//! a crash leaves a list of files the next start deletes.

use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// Sidecar files SQLite may leave next to a temporary book.
const SIDECARS: &[&str] = &["-wal", "-shm", "-journal"];

pub struct PendingImports {
    journal: PathBuf,
    lock: Mutex<()>,
}

impl PendingImports {
    #[must_use]
    pub fn new(journal: PathBuf) -> PendingImports {
        PendingImports {
            journal,
            lock: Mutex::new(()),
        }
    }

    fn read(&self) -> io::Result<Vec<PathBuf>> {
        match fs::read_to_string(&self.journal) {
            Ok(text) => Ok(text
                .lines()
                .filter(|l| !l.is_empty())
                .map(PathBuf::from)
                .collect()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    /// Replaces the journal atomically: a crash leaves the old list or the new one.
    fn write(&self, paths: &[PathBuf]) -> io::Result<()> {
        if let Some(parent) = self.journal.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let mut temp = self.journal.clone().into_os_string();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        {
            let mut file = fs::File::create(&temp)?;
            for p in paths {
                let text = p
                    .to_str()
                    .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "path isn't UTF-8"))?;
                writeln!(file, "{text}")?;
            }
            file.sync_all()?;
        }
        fs::rename(&temp, &self.journal)
    }

    /// Lists `temp` before it is created.
    pub fn begin(&self, temp: &Path) -> io::Result<()> {
        let _guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut paths = self.read()?;
        paths.push(temp.to_owned());
        self.write(&paths)
    }

    /// Unlists `temp` after it was renamed into place or removed.
    pub fn end(&self, temp: &Path) -> io::Result<()> {
        let _guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut paths = self.read()?;
        paths.retain(|p| p != temp);
        self.write(&paths)
    }

    /// Deletes every listed file that still exists (with its SQLite sidecars) and empties
    /// the journal. Returns how many listed files were deleted. Called at start-up, before
    /// any import can run.
    pub fn clean_up(&self) -> io::Result<u32> {
        let _guard = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut deleted = 0;
        for p in self.read()? {
            match fs::remove_file(&p) {
                Ok(()) => deleted += 1,
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
            for suffix in SIDECARS {
                let mut sidecar = p.clone().into_os_string();
                sidecar.push(suffix);
                let _ = fs::remove_file(PathBuf::from(sidecar));
            }
        }
        self.write(&[])?;
        Ok(deleted)
    }
}
