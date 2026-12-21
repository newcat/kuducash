//! DOM-DATA-MODEL-AC6: no SQL arithmetic, aggregation or numeric comparison on decimal
//! columns. All SQL of the crate lives in src/sql/, which this test scans.

use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;

const DECIMAL_COLUMNS: &[&str] = &[
    "value",
    "amount",
    "void_value",
    "void_amount",
    "balance",
    "last_statement_balance",
    "pending_statement_balance",
];

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every string literal (plain or raw) in a Rust source file.
fn string_literals(source: &str) -> Vec<String> {
    let raw = Regex::new(r##"r#*"(?s:(.*?))"#*"##).unwrap();
    let plain = Regex::new(r#""((?:[^"\\]|\\.)*)""#).unwrap();
    let mut out: Vec<String> = raw.captures_iter(source).map(|c| c[1].to_owned()).collect();
    let without_raw = raw.replace_all(source, "");
    out.extend(plain.captures_iter(&without_raw).map(|c| c[1].to_owned()));
    out
}

/// The offending lines of `sql` (with `--` comments removed).
fn violations(sql: &str) -> Vec<String> {
    let mut found = Vec::new();
    for column in DECIMAL_COLUMNS {
        let col = format!(r"(?:\w+\.)?\b{column}\b");
        let patterns = [
            format!(r"(?i)\b(SUM|TOTAL|AVG|MIN|MAX|CAST|ABS|ROUND)\s*\([^)]*{col}"),
            format!(r"(?i){col}\s*([-+*/%<>]|BETWEEN\b)"),
            format!(r"([-+*/%<>])\s*{col}"),
            format!(r"{col}\s*=\s*-?[0-9]"),
        ];
        for line in sql.lines().map(|l| l.split("--").next().unwrap_or("")) {
            for pattern in &patterns {
                if Regex::new(pattern).unwrap().is_match(line) {
                    found.push(format!("{column}: {}", line.trim()));
                }
            }
        }
    }
    found
}

fn crate_sql() -> Vec<(String, String)> {
    let dir = crate_dir().join("src/sql");
    let mut sql: Vec<(String, String)> = ["schema_v1.sql", "schema_v2.sql", "migrate_v2.sql"]
        .into_iter()
        .map(|f| (f.to_owned(), fs::read_to_string(dir.join(f)).unwrap()))
        .collect();
    let queries = fs::read_to_string(dir.join("queries.rs")).unwrap();
    sql.extend(
        string_literals(&queries)
            .into_iter()
            .map(|s| ("queries.rs".to_owned(), s)),
    );
    sql
}

#[test]
fn dom_data_model_ac6_no_sql_arithmetic_on_decimal_columns() {
    let mut all = Vec::new();
    for (file, sql) in crate_sql() {
        all.extend(violations(&sql).into_iter().map(|v| format!("{file}: {v}")));
    }
    assert!(
        all.is_empty(),
        "decimal columns used in SQL arithmetic:\n{}",
        all.join("\n")
    );
}

#[test]
fn sql_check_catches_violations() {
    for bad in [
        "SELECT SUM(amount) FROM split",
        "SELECT total(s.value) FROM split s",
        "WHERE s.value > 0",
        "WHERE 0 < amount",
        "ORDER BY CAST(balance AS REAL)",
        "SELECT value * 2 FROM price",
        "WHERE amount = 0",
        "WHERE void_amount BETWEEN '1' AND '2'",
        "SELECT max(last_statement_balance) FROM account",
    ] {
        assert!(!violations(bad).is_empty(), "not flagged: {bad}");
    }
    for good in [
        "WHERE value = ?1",
        "INSERT INTO split (value, amount) VALUES (?1, ?2)",
        "SELECT value, amount FROM split WHERE account_id = ?1",
        "CHECK ((void_value IS NULL) = (void_amount IS NULL))",
        "value TEXT NOT NULL, -- decimal > 0 is checked by the domain",
        "last_statement_balance TEXT",
    ] {
        assert!(violations(good).is_empty(), "flagged: {good}");
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn sql_lives_only_in_the_sql_module() {
    let statement =
        Regex::new(r"(?i)^\s*(SELECT|INSERT|UPDATE|DELETE|CREATE|DROP|ALTER|WITH|REPLACE)\b")
            .unwrap();
    let sql_dir = crate_dir().join("src/sql");
    let mut files = Vec::new();
    rust_files(&crate_dir().join("src"), &mut files);
    let mut offenders = Vec::new();
    for file in files.iter().filter(|f| !f.starts_with(&sql_dir)) {
        let source = fs::read_to_string(file).unwrap();
        // Unit-test modules may build their own throwaway schemas.
        let production = source.split("#[cfg(test)]").next().unwrap_or("");
        for literal in string_literals(production) {
            if statement.is_match(&literal) {
                offenders.push(format!(
                    "{}: {}",
                    file.display(),
                    literal.lines().next().unwrap_or("")
                ));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "SQL outside src/sql/:\n{}",
        offenders.join("\n")
    );
}
