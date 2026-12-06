set shell := ["bash", "-euo", "pipefail", "-c"]

# Run the quality gate.
default: check

# Install the tools the gate needs.
setup:
    cargo deny --version >/dev/null 2>&1 || cargo install --locked cargo-deny --version 0.22.3

# Format all Rust code.
fmt:
    cargo fmt --all

# Run all tests.
test:
    cargo test --workspace

# The quality gate: formatting, lints, tests, dependency policy.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    just gen-check
    cargo deny check

# Regenerate the TypeScript types of the API contract (ADR 0003).
gen:
    cargo run -q -p ocash-api --bin gen-ts

# Fail when the committed TypeScript types are out of date.
gen-check:
    cargo test -q -p ocash-api --test generated

# Run the desktop app.
dev:
    cargo run -p ocash-desktop

# Run the web server (`just serve --config ocash.toml`).
serve *ARGS:
    cargo run -p ocash-server -- {{ARGS}}

# Generate the reference book of NFR-PERFORMANCE (deterministic from the seed).
gen-reference-book *ARGS:
    cargo run --release -p ocash-devtools --bin gen-reference-book -- {{ARGS}}

# The hot-path tests P1-P4 and the reference-book check (NFR-PERFORMANCE 4), in release mode.
perf:
    cargo test --release -p ocash-devtools --test hot_paths --test refbook -- --ignored --nocapture --test-threads=1
