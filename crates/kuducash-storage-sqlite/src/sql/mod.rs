//! All SQL of the storage crate lives in this module (DOM-DATA-MODEL-AC6).

pub(crate) mod queries;

pub(crate) const SCHEMA_V1: &str = include_str!("schema_v1.sql");
