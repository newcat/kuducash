//! All SQL of the storage crate lives in this module (DOM-DATA-MODEL-AC6).

pub(crate) mod queries;

/// The first format. Kept for tests of the migration machinery; new books use v2.
#[cfg(test)]
pub(crate) const SCHEMA_V1: &str = include_str!("schema_v1.sql");
pub(crate) const SCHEMA_V2: &str = include_str!("schema_v2.sql");
pub(crate) const MIGRATE_V2: &str = include_str!("migrate_v2.sql");
