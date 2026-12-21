//! The message keys the core sends to the UI (NFR-I18N 7.5): error codes, history
//! summaries and passphrase-strength feedback. The UI's catalog check needs every one of
//! them to have an English message (NFR-I18N-AC14).
//!
//! Rust can't enumerate the codes of error enums with payloads, so `just gen` finds them
//! in the workspace sources (M5 plan, decision 4):
//! - literals on a line that builds an `ApiError::new(…)`, so that
//!   `ApiError::new(reason.map_or("session.unknown", …))` counts too;
//! - literals returned by match arms, `=> "a.b"`;
//! - literals after `code:`, as in `AppError::Store { code: "storage.io" }`;
//! - every literal that starts with `history.`.
//!
//! The starter templates' category names (`template.category.<slug>`) come from the
//! templates themselves.
//!
//! Only literals shaped like keys (`a.b`, lower case and underscores) count.

use std::collections::BTreeSet;
use std::path::Path;

/// The keys, by kind.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct MessageKeys {
    pub errors: BTreeSet<String>,
    pub history: BTreeSet<String>,
    pub strength: BTreeSet<String>,
    pub templates: BTreeSet<String>,
}

impl MessageKeys {
    fn add(&mut self, key: &str) {
        let set = if key.starts_with("history.") {
            &mut self.history
        } else if key.starts_with("strength.") {
            &mut self.strength
        } else {
            &mut self.errors
        };
        set.insert(key.to_owned());
    }

    /// Pretty JSON, sorted, with a trailing newline.
    #[must_use]
    pub fn to_json(&self) -> String {
        let list = |s: &BTreeSet<String>| {
            s.iter()
                .map(|k| format!("    \"{k}\""))
                .collect::<Vec<_>>()
                .join(",\n")
        };
        format!(
            "{{\n  \"errors\": [\n{}\n  ],\n  \"history\": [\n{}\n  ],\n  \"strength\": [\n{}\n  ],\n  \"templates\": [\n{}\n  ]\n}}\n",
            list(&self.errors),
            list(&self.history),
            list(&self.strength),
            list(&self.templates)
        )
    }
}

/// Whether `s` looks like a message key: `a.b`, `a.b_c.d`, …
fn is_key(s: &str) -> bool {
    let mut parts = s.split('.');
    let first = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    let ok = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    ok(first) && !rest.is_empty() && rest.iter().all(|p| ok(p))
}

/// The string literals of one line, with the text before each.
fn literals(line: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            break;
        }
        if bytes[i] == b'"' {
            let start = i + 1;
            let mut j = start;
            while j < bytes.len() && bytes[j] != b'"' {
                if bytes[j] == b'\\' {
                    j += 1;
                }
                j += 1;
            }
            if j >= bytes.len() {
                break;
            }
            out.push((&line[..i], &line[start..j]));
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

fn scan_source(text: &str, keys: &mut MessageKeys) {
    for line in text.lines() {
        let builds_error = line.contains("ApiError::new(");
        for (before, lit) in literals(line) {
            if !is_key(lit) {
                continue;
            }
            let before = before.trim_end();
            if builds_error
                || before.ends_with("=>")
                || before.ends_with("code:")
                || lit.starts_with("history.")
            {
                keys.add(lit);
            }
        }
    }
}

fn walk(dir: &Path, keys: &mut MessageKeys) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::path);
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, keys)?;
        } else if path.extension().is_some_and(|e| e == "rs") {
            scan_source(&std::fs::read_to_string(&path)?, keys);
        }
    }
    Ok(())
}

/// Scans `crates/*/src` and `apps/*/src` under `workspace_root`, except the developer tools.
///
/// # Panics
/// When the sources can't be read: this runs only in `just gen` and its test.
#[must_use]
pub fn scan(workspace_root: &Path) -> MessageKeys {
    let mut keys = MessageKeys::default();
    for group in ["crates", "apps"] {
        let mut members: Vec<_> = std::fs::read_dir(workspace_root.join(group))
            .expect("workspace folder")
            .filter_map(Result::ok)
            .map(|e| e.path())
            // Developer tools never talk to the UI.
            .filter(|p| !p.ends_with("kuducash-devtools"))
            .map(|p| p.join("src"))
            .filter(|p| p.is_dir())
            .collect();
        members.sort();
        for src in members {
            walk(&src, &mut keys).expect("readable sources");
        }
    }
    // A summary key without the `history.` prefix (FEAT-PRICE-PROVIDERS 7.5).
    keys.history
        .insert(kuducash_app::summary::PRICES_FETCHED.to_owned());
    keys.templates = kuducash_app::templates::all_category_slugs()
        .into_iter()
        .map(|slug| format!("template.category.{slug}"))
        .collect();
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_found_in_their_positions_only() {
        let mut k = MessageKeys::default();
        scan_source(
            r#"Foo::A => "money.scale",
            let e = ApiError::new("api.bad_request");
            ApiError::new(reason.map_or("session.unknown", code)),
            let file = "book.kuducash"; // not a key position
            summary("history.undo", x) // "ignored.comment"
            Foo::B => "Not.a_key",
            AppError::Store { code: "storage.io" },"#,
            &mut k,
        );
        assert_eq!(
            k.errors.iter().map(String::as_str).collect::<Vec<_>>(),
            [
                "api.bad_request",
                "money.scale",
                "session.unknown",
                "storage.io"
            ]
        );
        assert!(k.history.contains("history.undo"));
    }
}
