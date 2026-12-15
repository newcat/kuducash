//! Book file names (FEAT-BOOK-CREATE 2, step 1, rules 1–2).

use std::path::{Path, PathBuf};

use jiff::Timestamp;

use crate::BackupReason;

/// The name of a backup of the book at `path` written at `at` (DOM-BOOK rule 18):
/// `<stem>.backup-<YYYYMMDD-HHMMSS>-<reason>.kuducash`, in UTC.
#[must_use]
pub fn backup_file_name(path: &Path, at: Timestamp, reason: BackupReason) -> String {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("book");
    format!(
        "{stem}.backup-{}-{}.kuducash",
        at.strftime("%Y%m%d-%H%M%S"),
        reason.as_text()
    )
}

/// The longest file stem, in code points.
const MAX_STEM: usize = 100;

/// A file stem for a book called `name`: characters no supported OS allows in file names
/// become `-`, leading and trailing dots and spaces go, and the result is cut to 100
/// characters. An empty result becomes "book".
#[must_use]
pub fn book_file_stem(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trim = |c: char| c == '.' || c == ' ';
    let cut: String = replaced.trim_matches(trim).chars().take(MAX_STEM).collect();
    // Cutting can leave a trailing dot or space again.
    let stem = cut.trim_matches(trim);
    if stem.is_empty() {
        "book".to_owned()
    } else {
        stem.to_owned()
    }
}

/// `<stem>.kuducash` in `folder`, or `<stem> (2).kuducash`, `(3)`, … when taken. Creation still
/// refuses to overwrite (DOM-BOOK rule 9); this only picks the name.
#[must_use]
pub fn free_book_path(folder: &Path, stem: &str) -> PathBuf {
    let first = folder.join(format!("{stem}.kuducash"));
    if !first.exists() {
        return first;
    }
    (2u32..)
        .map(|n| folder.join(format!("{stem} ({n}).kuducash")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_book_create_ac2_file_name_from_book_name() {
        assert_eq!(book_file_stem("Haus: 2026/27?"), "Haus- 2026-27-");
        assert_eq!(book_file_stem("  .My finances. "), "My finances");
        assert_eq!(book_file_stem(&"a".repeat(150)).chars().count(), 100);
        assert_eq!(book_file_stem("\u{7}tab"), "-tab");
        assert_eq!(book_file_stem("<>:\"/\\|?*"), "---------");
        assert_eq!(book_file_stem(" .. "), "book");
    }

    #[test]
    fn feat_book_create_ac2_existing_file_gets_a_number_and_stays_untouched() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Haus- 2026-27-.kuducash"), b"keep").unwrap();
        assert_eq!(
            free_book_path(dir.path(), "Haus- 2026-27-"),
            dir.path().join("Haus- 2026-27- (2).kuducash")
        );
        std::fs::write(dir.path().join("Haus- 2026-27- (2).kuducash"), b"x").unwrap();
        assert_eq!(
            free_book_path(dir.path(), "Haus- 2026-27-"),
            dir.path().join("Haus- 2026-27- (3).kuducash")
        );
        assert_eq!(
            std::fs::read(dir.path().join("Haus- 2026-27-.kuducash")).unwrap(),
            b"keep"
        );
    }

    #[test]
    fn free_book_path_without_conflict_is_the_plain_name() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            free_book_path(dir.path(), "My finances"),
            dir.path().join("My finances.kuducash")
        );
    }
}
