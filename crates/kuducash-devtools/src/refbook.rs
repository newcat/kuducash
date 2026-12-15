//! The reference book of NFR-PERFORMANCE 1.1: generated through the normal commands from a
//! fixed seed, so two runs give identical books (apart from an encryption salt).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use jiff::civil::{Date, date};
use kuducash_app::ports::BookStore;
use kuducash_app::session::{
    AccountDraft, BookSession, CommodityChoice, PriceDraft, SecurityDraft, SplitDraft,
    TransactionDraft,
};
use kuducash_app::{AppError, Clock, Origin};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId, TransactionId};
use kuducash_domain::money::Namespace;
use kuducash_domain::price::PriceSource;
use kuducash_domain::transaction::{ReconcileState, Transaction};
use kuducash_storage_sqlite::{
    Book, DumpScope, Encryption, NewBook, OpenOutcome, create_book_with_ids, open_book,
};
use rust_decimal::Decimal;

use crate::seeded::{SeededIds, StepClock};

/// The seed `just gen-reference-book` and `just perf` use.
pub const DEFAULT_SEED: u64 = 20_261_205;

/// The size of a generated book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub years: u16,
    pub transactions: u32,
    pub accounts: u16,
    pub largest_account: u32,
    pub currencies: u8,
    pub securities: u8,
    pub prices: u32,
    pub history_entries: u32,
}

impl Profile {
    /// NFR-PERFORMANCE 1.1. About 230,000 splits follow from the transaction mix.
    #[must_use]
    pub fn reference() -> Profile {
        Profile {
            years: 20,
            transactions: 100_000,
            accounts: 300,
            largest_account: 40_000,
            currencies: 4,
            securities: 15,
            prices: 10_000,
            history_entries: 150_000,
        }
    }

    /// A hundredth of the reference book, for quick tests. Its accounts are 60, because
    /// the fixed structure (15 holdings among them) needs 32.
    #[must_use]
    pub fn small() -> Profile {
        Profile {
            years: 20,
            transactions: 1_000,
            accounts: 60,
            largest_account: 400,
            currencies: 4,
            securities: 15,
            prices: 100,
            history_entries: 1_500,
        }
    }

    /// The splits the transaction mix gives: 88 % with 2 splits, 12 % with 3–6.
    #[must_use]
    pub fn expected_splits(&self) -> u64 {
        u64::from(self.transactions) * 23 / 10
    }
}

/// What a book contains, for comparing with a profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counts {
    pub transactions: u64,
    pub splits: u64,
    pub accounts: u64,
    pub largest_account: u64,
    pub currencies: u64,
    pub securities: u64,
    pub prices: u64,
    pub history_entries: u64,
}

const START: (i16, i8, i8) = (2006, 1, 1);
const FOREIGN: [(&str, i64); 3] = [("USD", 110), ("GBP", 85), ("CHF", 95)];

fn start() -> Date {
    date(START.0, START.1, START.2)
}

/// SplitMix64 for choices that must repeat exactly.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// An amount of `lo..hi` cents.
    fn cents(&mut self, lo: i64, hi: i64) -> Decimal {
        let span = u64::try_from(hi - lo).unwrap_or(1);
        Decimal::new(lo + i64::try_from(self.below(span)).unwrap_or(0), 2)
    }
}

fn err() -> AppError {
    AppError::Store {
        code: "devtools.generator",
    }
}

fn name(s: &str) -> Result<AccountName, AppError> {
    Ok(AccountName::parse(s)?)
}

fn split(account: AccountId, value: Decimal, amount: Decimal) -> SplitDraft {
    SplitDraft {
        id: None,
        account,
        value,
        amount,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
    }
}

fn draft(
    currency: CommodityId,
    day: Date,
    description: String,
    splits: Vec<SplitDraft>,
) -> TransactionDraft {
    TransactionDraft {
        currency,
        post_date: day,
        number: None,
        description,
        notes: None,
        splits,
    }
}

/// The accounts transactions use.
struct Chart {
    eur: CommodityId,
    main: AccountId,
    savings: AccountId,
    cash: AccountId,
    card: AccountId,
    brokerage: AccountId,
    foreign: Vec<(AccountId, i64)>,
    holdings: Vec<AccountId>,
    salary: AccountId,
    interest: AccountId,
    dividends: AccountId,
    categories: Vec<AccountId>,
}

struct Generator<'a> {
    s: BookSession<Book>,
    clock: Arc<StepClock>,
    rng: Rng,
    profile: &'a Profile,
}

impl Generator<'_> {
    fn at(&self, day: Date) -> Result<(), AppError> {
        let t: Timestamp = format!("{day}T08:00:00Z").parse().map_err(|_| err())?;
        self.clock.set(t);
        Ok(())
    }

    fn account(
        &self,
        n: &str,
        class: AccountClass,
        kind: AccountKind,
        commodity: CommodityChoice,
        parent: Option<AccountId>,
        placeholder: bool,
    ) -> Result<(AccountId, CommodityId), AppError> {
        let a = self
            .s
            .create_account(
                Origin::System,
                AccountDraft {
                    name: name(n)?,
                    class,
                    kind: Some(kind),
                    commodity,
                    parent,
                    placeholder,
                    hidden: false,
                    code: None,
                    description: None,
                    notes: None,
                    statement_ref: None,
                },
            )?
            .value;
        Ok((a.id, a.commodity))
    }

    /// The chart of accounts: a fixed structure, then expense groups of up to nine
    /// categories until the profile's account count is reached.
    fn chart(&mut self) -> Result<Chart, AppError> {
        use AccountClass::*;
        use AccountKind::*;
        let eur = self.s.store().read(|r| r.commodities())?[0].id();
        let e = || CommodityChoice::Existing(eur);
        let count = std::cell::Cell::new(0_u16);
        let add = |g: &Self, n: &str, class, kind, c, parent, placeholder| {
            count.set(count.get() + 1);
            g.account(n, class, kind, c, parent, placeholder)
                .map(|x| x.0)
        };
        let assets = add(self, "Assets", Asset, Other, e(), None, true)?;
        let main = add(self, "Main bank", Asset, Bank, e(), Some(assets), false)?;
        let savings = add(self, "Savings", Asset, Bank, e(), Some(assets), false)?;
        let cash = add(self, "Cash", Asset, Cash, e(), Some(assets), false)?;
        let brokerage = add(
            self,
            "Brokerage cash",
            Asset,
            Bank,
            e(),
            Some(assets),
            false,
        )?;
        let mut foreign = Vec::new();
        for (code, rate) in FOREIGN {
            let id = add(
                self,
                &format!("{code} account"),
                Asset,
                Bank,
                CommodityChoice::Currency(code.into()),
                Some(assets),
                false,
            )?;
            foreign.push((id, rate));
        }
        let investments = add(self, "Investments", Asset, Other, e(), Some(assets), true)?;
        let mut holdings = Vec::new();
        for n in 1..=self.profile.securities {
            let security = self
                .s
                .create_security(
                    Origin::System,
                    SecurityDraft {
                        namespace: "XETR".into(),
                        symbol: format!("SEC{n:02}"),
                        name: format!("Security {n}"),
                        scale: 4,
                    },
                )?
                .value
                .id();
            holdings.push(add(
                self,
                &format!("Holding SEC{n:02}"),
                Asset,
                Investment,
                CommodityChoice::Existing(security),
                Some(investments),
                false,
            )?);
        }
        let liabilities = add(self, "Liabilities", Liability, Other, e(), None, true)?;
        let card = add(
            self,
            "Credit card",
            Liability,
            CreditCard,
            e(),
            Some(liabilities),
            false,
        )?;
        add(
            self,
            "Opening Balances",
            Equity,
            OpeningBalance,
            e(),
            None,
            false,
        )?;
        let income = add(self, "Income", Income, Category, e(), None, true)?;
        let salary = add(self, "Salary", Income, Category, e(), Some(income), false)?;
        let interest = add(self, "Interest", Income, Category, e(), Some(income), false)?;
        let dividends = add(
            self,
            "Dividends",
            Income,
            Category,
            e(),
            Some(income),
            false,
        )?;
        let expenses = add(self, "Expenses", Expense, Category, e(), None, true)?;
        let mut categories = Vec::new();
        let mut group_n = 0;
        while count.get() < self.profile.accounts {
            group_n += 1;
            let group = add(
                self,
                &format!("Group {group_n:02}"),
                Expense,
                Category,
                e(),
                Some(expenses),
                true,
            )?;
            for c in 1..=9 {
                if count.get() >= self.profile.accounts {
                    break;
                }
                categories.push(add(
                    self,
                    &format!("Category {group_n:02}.{c}"),
                    Expense,
                    Category,
                    e(),
                    Some(group),
                    false,
                )?);
            }
        }
        if categories.is_empty() {
            return Err(err());
        }
        Ok(Chart {
            eur,
            main,
            savings,
            cash,
            card,
            brokerage,
            foreign,
            holdings,
            salary,
            interest,
            dividends,
            categories,
        })
    }

    fn category(&mut self, c: &Chart) -> AccountId {
        let i = usize::try_from(self.rng.below(c.categories.len() as u64)).unwrap_or(0);
        c.categories[i]
    }

    fn payment(&mut self, c: &Chart, from: AccountId, day: Date, i: u32) -> TransactionDraft {
        let to = self.category(c);
        let a = self.rng.cents(100, 20_000);
        draft(
            c.eur,
            day,
            format!("Payment {i}"),
            vec![split(to, a, a), split(from, -a, -a)],
        )
    }

    /// Transaction `i` of the base set: the main bank takes exactly 40 %, 12 % have 3–6
    /// splits (sizes cycling), the rest is a mix of everyday kinds.
    fn transaction(&mut self, c: &Chart, i: u32, multi: &mut u32, day: Date) -> TransactionDraft {
        let from = match i % 5 {
            0 | 1 => c.main,
            2 => c.card,
            3 => c.cash,
            _ => c.savings,
        };
        if matches!(i % 25, 3 | 11 | 19) {
            let size = 3 + (*multi % 4);
            *multi += 1;
            let mut splits = Vec::new();
            let mut total = Decimal::ZERO;
            for _ in 1..size {
                let a = self.rng.cents(100, 10_000);
                total += a;
                splits.push(split(self.category(c), a, a));
            }
            splits.push(split(from, -total, -total));
            return draft(c.eur, day, format!("Shopping {i}"), splits);
        }
        if i.is_multiple_of(50) {
            let a = self.rng.cents(250_000, 400_000);
            return draft(
                c.eur,
                day,
                format!("Salary {i}"),
                vec![split(c.main, a, a), split(c.salary, -a, -a)],
            );
        }
        if i % 5 != 4 {
            return self.payment(c, from, day, i);
        }
        match (i / 5) % 10 {
            4 => {
                let h = c.holdings
                    [usize::try_from(u64::from(i / 50) % c.holdings.len() as u64).unwrap_or(0)];
                let shares = Decimal::new(
                    i64::try_from(self.rng.below(50) + 1).unwrap_or(1) * 10_000,
                    4,
                );
                let value = self.rng.cents(10_000, 500_000);
                draft(
                    c.eur,
                    day,
                    format!("Buy {i}"),
                    vec![split(h, value, shares), split(c.brokerage, -value, -value)],
                )
            }
            5 => {
                let (account, rate) =
                    c.foreign[usize::try_from(u64::from(i / 50) % 3).unwrap_or(0)];
                let value = self.rng.cents(10_000, 200_000);
                let amount = value * Decimal::new(rate, 2);
                let amount = amount.round_dp(2);
                draft(
                    c.eur,
                    day,
                    format!("Transfer {i}"),
                    vec![
                        split(account, value, amount),
                        split(c.savings, -value, -value),
                    ],
                )
            }
            6 => {
                let a = self.rng.cents(1_000, 50_000);
                draft(
                    c.eur,
                    day,
                    format!("Dividend {i}"),
                    vec![split(c.brokerage, a, a), split(c.dividends, -a, -a)],
                )
            }
            7 => {
                let a = self.rng.cents(100, 5_000);
                draft(
                    c.eur,
                    day,
                    format!("Interest {i}"),
                    vec![split(c.savings, a, a), split(c.interest, -a, -a)],
                )
            }
            8 | 9 => self.payment(c, c.savings, day, i),
            _ => self.payment(c, c.card, day, i),
        }
    }

    fn day_of(&self, i: u32, n: u32) -> Result<Date, AppError> {
        let days = i64::from(self.profile.years) * 365;
        let offset = i64::from(i) * days / i64::from(n.max(1));
        start()
            .checked_add(jiff::Span::new().days(offset))
            .map_err(|_| err())
    }

    fn edit(&mut self, t: &Transaction) -> Result<(), AppError> {
        let edit = TransactionDraft {
            currency: t.currency,
            post_date: t.post_date,
            number: t.number.clone(),
            description: format!("{} (edited)", t.description),
            notes: t.notes.clone(),
            splits: t
                .splits
                .iter()
                .map(|s| SplitDraft {
                    id: Some(s.id),
                    account: s.account,
                    value: s.value,
                    amount: s.amount,
                    memo: s.memo.clone(),
                    action: s.action.clone(),
                    reconcile: s.reconcile,
                })
                .collect(),
        };
        self.s.update_transaction(Origin::Desktop, t.id, edit)?;
        Ok(())
    }

    fn run(&mut self) -> Result<(), AppError> {
        let c = self.chart()?;
        let n = self.profile.transactions;
        let mut ids: Vec<TransactionId> = Vec::with_capacity(usize::try_from(n).unwrap_or(0));
        let mut multi = 0;
        for i in 0..n {
            let day = self.day_of(i, n)?;
            self.at(day)?;
            let d = self.transaction(&c, i, &mut multi, day);
            ids.push(self.s.create_transaction(Origin::Desktop, d)?.value.id);
        }
        // Prices: fill up to the profile with User, Import and Online prices.
        let derived = self.s.store().read(|r| r.prices())?.len();
        let fill = usize::try_from(self.profile.prices)
            .unwrap_or(0)
            .saturating_sub(derived);
        let priced: Vec<CommodityId> = self
            .s
            .store()
            .read(|r| r.commodities())?
            .into_iter()
            .filter(|x| x.id() != c.eur)
            .map(|x| x.id())
            .collect();
        let sources = [PriceSource::User, PriceSource::Import, PriceSource::Online];
        for p in 0..fill {
            let commodity = priced[p % priced.len()];
            let source = sources[(p / priced.len()) % 3];
            let step = i64::try_from(p / (priced.len() * 3)).map_err(|_| err())?;
            let day = start()
                .checked_add(jiff::Span::new().days(step * 3))
                .map_err(|_| err())?;
            self.at(day)?;
            let value = self.rng.cents(50, 50_000);
            self.s.set_price(
                Origin::System,
                PriceDraft {
                    commodity,
                    currency: c.eur,
                    date: day,
                    value,
                    source,
                },
                None,
            )?;
        }
        // History: edits, void and unvoid, create and delete, undo and redo, up to the
        // profile; every pair leaves the counts of transactions and prices unchanged.
        let target = u64::from(self.profile.history_entries);
        let count = |g: &Self| -> Result<u64, AppError> {
            let c = g.s.store().history_count_for_tests()?;
            u64::try_from(c).map_err(|_| err())
        };
        let mut have = count(self)?;
        let end = self.day_of(n, n)?;
        while have < target {
            let pick = ids[usize::try_from(self.rng.below(ids.len() as u64)).unwrap_or(0)];
            let t = self
                .s
                .store()
                .read(|r| r.transaction(pick))?
                .ok_or_else(err)?;
            let r = if target - have == 1 {
                0
            } else {
                self.rng.below(10)
            };
            self.at(t.post_date)?;
            match r {
                7 => {
                    self.s
                        .void_transaction(Origin::Desktop, t.id, "Generated")?;
                    self.s.unvoid_transaction(Origin::Desktop, t.id)?;
                    have += 2;
                }
                8 => {
                    self.at(end)?;
                    let d = self.payment(&c, c.card, end, n);
                    let id = self.s.create_transaction(Origin::Desktop, d)?.value.id;
                    self.s.delete_transaction(Origin::Desktop, id)?;
                    have += 2;
                }
                9 => {
                    self.s.undo(Origin::Desktop)?;
                    self.s.redo(Origin::Desktop)?;
                    have += 2;
                }
                _ => {
                    self.edit(&t)?;
                    have += 1;
                }
            }
        }
        Ok(())
    }
}

/// Generates a book with `profile` from `seed` at `path`, which must not exist.
pub fn generate(
    path: &Path,
    profile: &Profile,
    seed: u64,
    encryption: Encryption,
) -> Result<(), AppError> {
    let first: Timestamp = format!("{}T08:00:00Z", start())
        .parse()
        .map_err(|_| err())?;
    let clock = Arc::new(StepClock::new(first));
    let ids = Arc::new(SeededIds::new(seed));
    let book = create_book_with_ids(
        NewBook {
            path,
            // A fixed name: one taken from the file name would make two books differ.
            name: Some(kuducash_domain::book::BookName::parse("Reference book")?),
            default_currency: "EUR",
            encryption,
            origin: Origin::System,
        },
        clock.as_ref(),
        ids.as_ref(),
    )?;
    book.relax_durability_for_generation()?;
    let clock_dyn: Arc<dyn Clock> = clock.clone();
    let mut g = Generator {
        s: BookSession::new(book, clock_dyn, ids),
        clock,
        rng: Rng(seed ^ 0x5EED),
        profile,
    };
    g.run()?;
    g.s.into_store().close()?;
    Ok(())
}

/// The reference book for `seed`, generated once into `target/reference-book/` and
/// reused afterwards (NFR-PERFORMANCE 1.2).
pub fn cached_reference_book(seed: u64) -> Result<PathBuf, AppError> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/reference-book");
    std::fs::create_dir_all(&dir).map_err(|_| err())?;
    let path = dir.join(format!("reference-seed-{seed}.kuducash"));
    if !path.exists() {
        let partial = dir.join(format!("reference-seed-{seed}.partial.kuducash"));
        let _ = std::fs::remove_file(&partial);
        generate(&partial, &Profile::reference(), seed, Encryption::None)?;
        std::fs::rename(&partial, &path).map_err(|_| err())?;
    }
    Ok(path)
}

/// Counts what a (closed, unencrypted) book contains.
pub fn measure(path: &Path) -> Result<Counts, AppError> {
    let OpenOutcome::Opened(book) = open_book(path, None)? else {
        return Err(err());
    };
    let dump = book.logical_dump_for_tests(DumpScope::Data)?;
    let lines = |table: &str| {
        dump.lines()
            .filter(|l| l.starts_with(&format!("{table}|")))
            .count() as u64
    };
    let commodities = book.read(|r| r.commodities())?;
    let currencies = commodities
        .iter()
        .filter(|c| *c.namespace() == Namespace::Currency)
        .count() as u64;
    let accounts = book.read(|r| r.accounts())?;
    let largest = BookStore::read(&book, |r| {
        let mut most = 0;
        for a in &accounts {
            most = most.max(r.register_len(&[a.id])?);
        }
        Ok(most)
    })?;
    let history = u64::try_from(book.history_count_for_tests()?).map_err(|_| err())?;
    let counts = Counts {
        transactions: lines("txn"),
        splits: lines("split"),
        accounts: accounts.len() as u64,
        largest_account: largest,
        currencies,
        securities: commodities.len() as u64 - currencies,
        prices: lines("price"),
        history_entries: history,
    };
    book.close()?;
    Ok(counts)
}

/// Whether `counts` match `profile` within ±1 % (NFR-PERFORMANCE-AC1).
#[must_use]
pub fn matches(counts: &Counts, profile: &Profile) -> Vec<String> {
    let mut off = Vec::new();
    let mut check = |what: &str, got: u64, want: u64| {
        let tolerance = want / 100;
        if got.abs_diff(want) > tolerance {
            off.push(format!("{what}: {got}, expected {want} ± {tolerance}"));
        }
    };
    check(
        "transactions",
        counts.transactions,
        u64::from(profile.transactions),
    );
    check("splits", counts.splits, profile.expected_splits());
    check("accounts", counts.accounts, u64::from(profile.accounts));
    check(
        "largest account",
        counts.largest_account,
        u64::from(profile.largest_account),
    );
    check(
        "currencies",
        counts.currencies,
        u64::from(profile.currencies),
    );
    check(
        "securities",
        counts.securities,
        u64::from(profile.securities),
    );
    check("prices", counts.prices, u64::from(profile.prices));
    check(
        "history entries",
        counts.history_entries,
        u64::from(profile.history_entries),
    );
    off
}
