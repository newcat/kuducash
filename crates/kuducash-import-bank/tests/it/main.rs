//! The integration tests of `kuducash-import-bank`, in one test binary: one binary per test file
//! would link every dependency once per file, which costs link time and disk.

mod support;

mod camt;
mod csv_guess;
mod csv_split;
mod detect;
mod ofx;
