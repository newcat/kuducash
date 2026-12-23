<p align="center">
  <img src="docs/brand/kuducash-mark.svg" width="160" alt="KuduCash logo: a kudu's head on a gold coin" />
</p>

# KuduCash

**A modern, spec-driven evolution of GnuCash.**

KuduCash is personal and small-business accounting software built on real double-entry
bookkeeping. It aims to offer what GnuCash does well (correct accounting, flexible
account trees, multiple currencies, reconciliation, scheduled transactions, reports,
import of bank data) while fixing what it does poorly: a dated, hard-to-learn user
experience and a technical foundation that is hard to change safely.

> **Note by a human:** This project was originally intended to test spec-driven development ([more details](#how-this-project-works-spec-driven-development)).
> That also means that the code is basically completely AI generated.
> I still believe that the result is sound from a SW engineering perspective.
> However, I also understand the aversion against such "vibe-coded" projects.
> In that case, I can recommend the original [GnuCash](https://www.gnucash.org) or [Firefly III](https://firefly-iii.org/).

---

## Why KuduCash?

GnuCash is trustworthy and powerful, but:

- New users bounce off it. You need to understand accounting before you can track
  your groceries.
- Everyday tasks (entering a transaction, categorising an import, reconciling a
  statement) take more clicks and more knowledge than they should.
- The codebase is large, old and tightly coupled, which makes change slow and risky.

KuduCash keeps the accounting rigor and rebuilds the experience and the foundation.

## Goals

1. **Correct by construction.** Every transaction balances. Money is never a float.
   History is never silently lost. Correctness beats features, every time.
2. **Approachable without being dumbed down.** Beginners can work in plain language
   ("I paid 42 € for groceries from my checking account"). Experts keep full access
   to splits, accounts, commodities and the raw journal.
3. **Fast, keyboard-friendly daily work.** Entering, finding, categorising and
   reconciling transactions should be quick and pleasant.
4. **Your data is yours.** Local-first, open and documented file format, easy export,
   no lock-in, no mandatory cloud account. Books are **encrypted on disk by default**.
5. **A foundation that welcomes change.** A small, well-tested core with clear
   boundaries, so features can be added (by humans or agents) without fear.
6. **A clear path from GnuCash.** Importing an existing GnuCash book is a first-class
   feature, not an afterthought.

## Non-goals (for now)

- Full ERP functionality (inventory, manufacturing, payroll).
- Country-specific tax filing.
- A hosted SaaS offering. You can self-host KuduCash in web mode; sync may come later;
  neither is ever required.
- Multi-user access in web mode (single user for now).
- Byte-for-byte GnuCash compatibility in UI or file format. We import; we don't clone.

## Feature scope

Grouped by priority. Each item is one or more specs in [`specs/`](specs/); the
[spec index](specs/index.md) lists them with their status.

**MVP (first release)**

- Books: create from a starter template, open, encrypted by default, recovery key,
  unlock, optionally remembered on this device
- Account tree with accounts and categories (asset, liability, equity, income, expense),
  starting balances, balances in the sidebar
- Double-entry transactions with any number of splits, exact decimal amounts, multiple
  currencies with exchange rates
- Register: enter, edit, split, void and delete transactions, in plain language or with
  accounting terms
- Find and filter transactions
- Reconcile an account against a statement
- Overview: key figures, what needs attention, recent transactions
- Reports: net worth, income and spending, where the money goes, spending over time
- Prices of currencies and securities: view, enter and correct them
- Undo and redo of every change, with a book-wide and per-item history
- Import: GnuCash books (XML and SQLite), bank statements (OFX/QFX, CAMT.053, CSV) with
  review, duplicate matching and category suggestions learned from past transactions

Your data stays open in the MVP too: a book is a documented SQLite file
([DOM-DATA-MODEL](specs/domain/DOM-DATA-MODEL.md)) that standard SQLite and SQLCipher
tools can read.

**Added in 0.2.0**

- Fetching prices online with your own price provider scripts
- Securities: add, correct and delete funds, stocks and other investments

**Next**

- Export to CSV and open formats
- Scheduled / recurring transactions
- Budgets
- Investments: buy, sell and dividend forms, lots, capital gains
- Customisable reports and charts
- Scheduled backups, "Save a copy as"

**Later**

- Small-business features: customers, vendors, invoices, bills
- Optional sync between devices
- Plugin / scripting API

## How this project works: spec-driven development

KuduCash is built **spec-first**. The specifications are the source of truth; code is an
implementation of them, written largely by AI agents and reviewed by humans.

```
  idea ──► spec (draft) ──► review ──► spec (accepted) ──► implementation ──► verified
                                                              (agents)        (tests trace
                                                                               back to spec)
```

- **Specs fully define behaviour.** If behaviour isn't in a spec, it isn't a
  requirement. If code disagrees with a spec, one of them is a bug, and the spec is
  fixed first.
- **Every requirement is testable.** Each spec has numbered acceptance criteria, and
  each criterion is covered by at least one automated test that references its ID.
- **Architecture decisions are recorded** as ADRs in [`docs/adr/`](docs/adr/), so
  nobody (human or agent) has to guess why things are the way they are.
- **Small, reviewable changes.** One spec (or one part of one) per change.

See [`AGENTS.md`](AGENTS.md) for the detailed rules agents follow, which are also a
good reference for human contributors.

## Installing

Each [release](https://github.com/newcat/kuducash/releases) has:

- **Desktop app:** an installer for Windows (`.msi` or `-setup.exe`), macOS on Apple
  Silicon (`.dmg`), and Linux on x86_64 or ARM64 (`.deb`, `.rpm` or `.AppImage`).
- **Web server:** a package for Linux on x86_64 or ARM64, and the container image
  `ghcr.io/newcat/kuducash-server`. See [`apps/server/README.md`](apps/server/README.md).

The installers aren't signed yet, so your system warns you before installing:

- **Windows:** SmartScreen says it protected your PC. Click "More info", then "Run anyway".
- **macOS:** after the first attempt to open KuduCash, go to System Settings → Privacy &
  Security and click "Open Anyway".
- Compare a file with `SHA256SUMS` from the release to check that it's the one we built.

## Getting started (development)

You need the Rust toolchain (`rustup` picks the version from `rust-toolchain.toml`),
Node.js with pnpm (`corepack enable`), and [`just`](https://just.systems). On Linux, the
desktop app also needs the
[Tauri system dependencies](https://v2.tauri.app/start/prerequisites/).

```sh
just dev                                   # build the UI and run the desktop app
pnpm -C ui build                           # web mode: build the UI, then serve it
KUDUCASH_UI_FOLDER=ui/dist just serve --books-folder ~/books
just check                                 # the quality gate (slow)
```

The web server listens on `http://127.0.0.1:7342` and opens encrypted books only. Its
settings, and how to run it behind an HTTPS reverse proxy, are in
[`apps/server/README.md`](apps/server/README.md). How a release is made is in
[`docs/release.md`](docs/release.md).

## Repository layout

```
.
├── README.md           # this file: vision and overview
├── AGENTS.md           # rules and workflow for AI agents (and humans)
├── specs/              # the source of truth for behaviour
│   ├── _template.md    # template every spec starts from
│   ├── glossary.md     # canonical domain vocabulary
│   ├── domain/         # accounting model and invariants (accounts, splits, ...)
│   ├── features/       # user-facing features (register, reconcile, import, ...)
│   ├── nfr/            # security, performance, localisation
│   └── ux/             # UX principles, interaction patterns, design system
├── docs/
│   ├── adr/            # architecture decision records
│   └── architecture.md # system overview, module boundaries
├── crates/             # Rust libraries: domain, app, storage, api, importers
├── apps/
│   ├── desktop/        # Tauri desktop shell
│   └── server/         # self-hosted web server
├── ui/                 # Vue + TypeScript UI (shared by desktop and web)
├── e2e/                # end-to-end tests
├── tests/fixtures/     # synthetic sample books and import files
└── justfile            # `just check`, `just test`, `just dev`, ...
```

## Technology

KuduCash runs in two ways, built from one codebase and one UI:

- **Desktop app** for Windows, macOS and Linux.
- **Self-hosted web server** for a single user (for example on a home server or NAS),
  used from any browser.

Mobile apps may come later; they are not a primary target.

**Encryption:** books are encrypted at rest with SQLCipher (optional, on by default),
with an optional recovery key. In web mode the server stores no password: logging in
_is_ unlocking your book, and the key only lives in memory while you're logged in.
This protects copies of your data (stolen disks, backups). It does not protect against
someone who controls the running server. See
[ADR 0010](docs/adr/0010-encryption-at-rest.md).

| Layer                            | Technology                                                                                                       |
| -------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| Accounting core, storage, server | **Rust**: `rust_decimal` for exact money, SQLite/SQLCipher (one `.kuducash` file per book, encrypted by default) |
| Desktop shell                    | **Tauri 2**                                                                                                      |
| Web server                       | **axum** (`kuducash-server`)                                                                                     |
| UI                               | **Vue 3 + TypeScript**, Vite, Reka UI headless components, our own design system                                 |
| Tooling                          | `just`, Cargo, pnpm, Vitest, Playwright                                                                          |

One API contract, defined in Rust, is exposed over Tauri IPC on desktop and over HTTP
in web mode. The TypeScript types for it are generated from the Rust definitions, so the
two modes can't drift apart. The reasoning behind each choice is in the ADRs in
[`docs/adr/`](docs/adr/); the structure is described in
[`docs/architecture.md`](docs/architecture.md).

## UX principles (summary)

The full set lives in `specs/ux/`. In short:

- **Plain language first, accounting terms on demand.** Show "Money out" and
  "Category" by default; show "Credit", "Debit" and "Splits" when the user wants them.
- **Never lose work, always allow undo.** Every change is undoable; destructive
  actions are rare and confirmed.
- **Keyboard first, mouse friendly.** Every common action has a shortcut; data entry
  never forces the mouse.
- **Show, don't make users compute.** Running balances, reconciliation differences and
  validation errors are visible immediately and explained in human terms.
- **Sensible defaults, progressive disclosure.** A new book is useful in minutes;
  advanced options appear when they're relevant.
- **Accessible.** Keyboard navigation, screen-reader support, sufficient contrast,
  respect for OS settings (dark mode, font size, locale).

## Contributing

1. Read this README and [`AGENTS.md`](AGENTS.md).
2. To propose a feature or change behaviour: write or edit a spec in `specs/` using
   `specs/_template.md` and open it for review. Don't start with code.
3. To implement: pick an **accepted** spec, implement it following `AGENTS.md`, and
   link every test to the acceptance criteria it covers.
4. To change architecture: write an ADR in `docs/adr/`.

## License

KuduCash is free software under the **GNU Affero General Public License v3.0 or later**
([ADR 0008](docs/adr/0008-license.md)). The AGPL also covers network use: if you run a
modified KuduCash server for others, you must share your changes.
