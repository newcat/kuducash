//! Development tools for KuduCash: reproducible ids and clocks, the committed v1 fixture
//! book (DOM-DATA-MODEL 5.6). Not shipped.
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic, clippy::float_cmp)]

pub mod e2e_book;
pub mod fixture;
pub mod refbook;
pub mod seeded;
