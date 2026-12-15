//! The integration tests of `kuducash-storage-sqlite`, in one test binary: one binary per test file
//! would link every dependency once per file, which costs link time and disk.

mod common;

mod backup;
mod book_open;
mod checkpoint;
mod codec;
mod encryption;
mod files;
mod history;
mod history_index;
mod lock;
mod recent_reads;
mod repo;
mod report_reads;
mod rewrite;
mod schema;
mod sql_check;
mod text_index;
