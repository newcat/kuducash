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

# The quality gate: the UI gate, then formatting, lints, tests, dependency policy. Slow: run
# it once at the end of a feature branch; while working, check only the files you changed
# (AGENTS.md 4.3).
check: ui-check rust-lint rust-test

# The Rust half of the gate, split so CI can run each part in its own job.
rust-lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings

rust-test:
    cargo test --workspace
    just gen-check
    cargo deny check

# Install the UI dependencies exactly as locked.
ui-install:
    pnpm install --frozen-lockfile

# Build ui/dist, which the desktop crate embeds (Rust builds need it).
ui-build: ui-install
    pnpm -C ui build

# The UI gate (ADR 0009). It builds ui/dist, which the desktop crate embeds.
ui-check: ui-install
    pnpm -C ui lint
    pnpm -C ui typecheck
    pnpm -C ui test
    pnpm -C ui check:i18n
    pnpm -C ui check:styles
    pnpm -C ui build
    pnpm -C ui check:bundle

# Run the UI dev server (web mode; start `just serve` for the API).
dev-ui:
    pnpm -C ui dev

# End-to-end tests (Playwright): one journey through the built UI and a fresh server, and
# browser-only checks of the gallery build. Slow: run them once at the end of a feature
# branch or before a release, not while working (AGENTS.md 4.2); CI runs them in the UI
# job. Arguments go to Playwright, e.g. `just e2e --project=journey` or
# `just e2e --project=gallery`.
e2e *args: ui-install
    pnpm -C ui build
    pnpm -C ui build:gallery
    pnpm -C e2e exec playwright install chromium
    pnpm -C e2e exec playwright test {{args}}

# Regenerate the logo SVGs and render the app icons and favicons from them.
brand:
    python3 docs/brand/generate-logo.py
    node docs/brand/render-icons.mjs

# Regenerate the TypeScript types of the API contract (ADR 0003).
gen:
    cargo run -q -p kuducash-api --bin gen-ts

# Fail when the committed TypeScript types are out of date.
gen-check:
    cargo test -q -p kuducash-api --test it -- generated::

# Run the desktop app (it embeds the built UI).
dev: ui-install
    pnpm -C ui build
    cargo run -p kuducash-desktop

# Run the web server (`just serve --config kuducash.toml`).
serve *ARGS:
    cargo run -p kuducash-server -- {{ARGS}}

# Generate the reference book of NFR-PERFORMANCE (deterministic from the seed).
gen-reference-book *ARGS:
    cargo run --release -p kuducash-devtools --bin gen-reference-book -- {{ARGS}}

# The hot-path tests P1-P4, the reference-book check (NFR-PERFORMANCE 4), the bank
# statement import (FEAT-IMPORT-BANK-AC29) and the
# GnuCash import check (FEAT-IMPORT-GNUCASH), in release mode. Run it once at the end of a
# feature branch (AGENTS.md 4.3).
perf:
    cargo test --release -p kuducash-devtools --test hot_paths --test refbook --test statement_perf -- --ignored --nocapture --test-threads=1
    cargo test --release -p kuducash-import-gnucash --test it -- --ignored --nocapture perf::
    pnpm -C ui test:perf

# The version of every crate and app: the one in the workspace Cargo.toml.
version:
    @sed -n '/^\[workspace\.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml

# The release notes of a version: its section of CHANGELOG.md, without the heading.
[script("bash", "-euo", "pipefail")]
release-notes VERSION:
    awk -v v="{{VERSION}}" '
        /^## / { if (found) exit; if ($2 == v) { found = 1; next } }
        found { print }
        END { if (!found) { print "CHANGELOG.md has no section \"## " v "\"" > "/dev/stderr"; exit 1 } }
    ' CHANGELOG.md

# Package the web server for a release (Linux, this machine's architecture): the binary, the
# built UI, an example config, the server README and the license, as
# dist/kuducash-server-<version>-linux-<x86_64|arm64>.tar.gz.
[script("bash", "-euo", "pipefail")]
package-server: ui-build
    [[ "$(uname -s)" == Linux ]] || { echo "the server is packaged on Linux only" >&2; exit 1; }
    case "$(uname -m)" in
        x86_64) arch=x86_64 ;;
        aarch64 | arm64) arch=arm64 ;;
        *) echo "unsupported architecture $(uname -m)" >&2; exit 1 ;;
    esac
    cargo build --release --locked -p kuducash-server
    name="kuducash-server-$(just version)-linux-$arch"
    rm -rf "dist/$name" "dist/$name.tar.gz"
    mkdir -p "dist/$name"
    cp target/release/kuducash-server apps/server/kuducash.example.toml apps/server/README.md LICENSE "dist/$name/"
    cp -r ui/dist "dist/$name/ui"
    tar -C dist -czf "dist/$name.tar.gz" "$name"
    rm -rf "dist/$name"
    echo "dist/$name.tar.gz"

# Prepare a release from a clean main: set the version, check that CHANGELOG.md has its
# section, commit and tag. Pushing starts the release workflow (docs/release.md).
[script("bash", "-euo", "pipefail")]
release VERSION:
    v="{{VERSION}}"
    [[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$ ]] || { echo "not a version: $v (X.Y.Z or X.Y.Z-rc.N, e.g. 0.1.0 or 0.1.0-rc.1)" >&2; exit 1; }
    [[ "$(git branch --show-current)" == main ]] || { echo "releases are made from main" >&2; exit 1; }
    [[ -z "$(git status --porcelain)" ]] || { echo "the working tree isn't clean" >&2; exit 1; }
    if git rev-parse -q --verify "refs/tags/v$v" >/dev/null; then echo "the tag v$v exists" >&2; exit 1; fi
    just release-notes "$v" >/dev/null
    sed -i.bak '/^\[workspace\.package\]/,/^\[/s/^version = ".*"$/version = "'"$v"'"/' Cargo.toml
    rm Cargo.toml.bak
    cargo update --workspace --quiet
    [[ "$(just version)" == "$v" ]] || { echo "couldn't set the version in Cargo.toml" >&2; exit 1; }
    if [[ -n "$(git status --porcelain)" ]]; then
        git commit --quiet -m "Release $v" Cargo.toml Cargo.lock
    fi
    git tag -a "v$v" -m "KuduCash $v"
    echo "Tagged v$v. Start the release with: git push origin main v$v"
