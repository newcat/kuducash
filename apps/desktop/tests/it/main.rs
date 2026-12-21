//! The integration tests of `kuducash-desktop`, in one test binary: one binary per test file
//! would link every dependency once per file, which costs link time and disk.

mod common;

mod capabilities;
mod clipboard;
mod config;
mod import;
mod ipc;
mod lifecycle;
mod os_open;
mod price_providers;
mod protection;
mod statement;
mod stop;
