//! Review Focus 1 of the M8 plan: whatever a GnuCash file holds, a check that says
//! "ready" hands over only entities the domain accepts, and the book can be written.

use crate::support;

use std::collections::HashMap;
use std::sync::Arc;

use kuducash_app::import::{CheckOutcome, ImportJob, PendingImports};
use kuducash_app::library::Library;
use kuducash_app::secret::NewEncryption;
use kuducash_app::{Origin, RandomIds, SystemClock};
use kuducash_domain::account::Account;
use kuducash_domain::book::BookName;
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::Commodity;
use kuducash_domain::price::validate_price;
use kuducash_domain::transaction::{TransactionContext, validate};
use kuducash_storage_sqlite::SqliteBookFiles;
use proptest::prelude::*;
use support::*;

const TYPES: &[&str] = &[
    "BANK",
    "CASH",
    "ASSET",
    "CREDIT",
    "LIABILITY",
    "INCOME",
    "EXPENSE",
    "EQUITY",
    "STOCK",
    "MUTUAL",
    "RECEIVABLE",
    "PAYABLE",
    "TRADING",
];
const COMMODITIES: &[&str] = &["EUR", "USD", "FUND:A", "FUND:B"];
const DENOMS: &[i64] = &[1, 2, 3, 10, 100, 1000, 100_000];

#[derive(Debug, Clone)]
struct GenAccount {
    kind: usize,
    commodity: usize,
    parent: Option<usize>,
}

#[derive(Debug, Clone)]
struct GenSplit {
    account: usize,
    value: i64,
    quantity: Option<(i64, usize)>,
}

#[derive(Debug, Clone)]
struct GenTxn {
    currency: usize,
    day: u32,
    denom: usize,
    splits: Vec<GenSplit>,
    balance: bool,
    void: bool,
}

#[derive(Debug, Clone)]
struct GenBook {
    fractions: (usize, usize),
    accounts: Vec<GenAccount>,
    txns: Vec<GenTxn>,
    prices: Vec<(usize, usize, i64, usize)>,
}

/// Mostly well-formed books, so that many are ready; the rest exercise the problems.
fn gen_book() -> impl Strategy<Value = GenBook> {
    let commodity = prop_oneof![8 => 0..2_usize, 2 => 2..COMMODITIES.len()];
    let accounts = prop::collection::vec(
        (0..TYPES.len(), commodity, prop::option::of(0..6_usize)),
        1..6,
    );
    // Value denominators a currency (fraction 100) holds exactly, mostly.
    let value_denom = prop_oneof![9 => 0..3_usize, 1 => 0..DENOMS.len()];
    let split = (
        0..6_usize,
        -100_000..100_000_i64,
        prop::option::weighted(0.2, (-100_000..100_000_i64, 0..DENOMS.len())),
    );
    let txn = (
        prop_oneof![9 => 0..2_usize, 1 => 0..COMMODITIES.len()],
        1..28_u32,
        value_denom,
        prop::collection::vec(split, 1..4),
        prop::bool::weighted(0.85),
        prop::bool::weighted(0.2),
    );
    (
        (0..DENOMS.len(), 0..DENOMS.len()),
        accounts,
        prop::collection::vec(txn, 0..6),
        prop::collection::vec(
            (
                0..COMMODITIES.len(),
                0..COMMODITIES.len(),
                -5..1000_i64,
                0..DENOMS.len(),
            ),
            0..3,
        ),
    )
        .prop_map(|(fractions, accounts, txns, prices)| GenBook {
            fractions,
            accounts: accounts
                .into_iter()
                .enumerate()
                .map(|(i, (kind, commodity, parent))| GenAccount {
                    kind,
                    commodity,
                    parent: parent.filter(|p| *p < i),
                })
                .collect(),
            txns: txns
                .into_iter()
                .map(|(currency, day, denom, splits, balance, void)| GenTxn {
                    currency,
                    day,
                    denom,
                    splits: splits
                        .into_iter()
                        .map(|(account, value, quantity)| GenSplit {
                            account,
                            value,
                            quantity,
                        })
                        .collect(),
                    balance,
                    void,
                })
                .collect(),
            prices,
        })
}

fn fixture(g: &GenBook) -> GncFixture {
    let mut f = GncFixture::new();
    f.currency("EUR").currency("USD");
    f.security("FUND", "A", "Fund A", DENOMS[g.fractions.0]);
    f.security("FUND", "B", "Fund B", DENOMS[g.fractions.1]);
    let mut paths: Vec<String> = Vec::new();
    let mut refs = Vec::new();
    for (i, a) in g.accounts.iter().enumerate() {
        let path = match a.parent {
            Some(p) => format!("{}:A{i}", paths[p]),
            None => format!("A{i}"),
        };
        refs.push(f.account(&path, TYPES[a.kind], COMMODITIES[a.commodity]));
        paths.push(path);
    }
    for (i, t) in g.txns.iter().enumerate() {
        let denom = DENOMS[t.denom];
        let mut splits: Vec<(AccountRef, String, String)> = Vec::new();
        let mut sum = 0_i64;
        for (k, s) in t.splits.iter().enumerate() {
            let value = if t.balance && k + 1 == t.splits.len() && k > 0 {
                -sum
            } else {
                s.value
            };
            sum += value;
            let quantity = match s.quantity {
                Some((num, d)) => format!("{num}/{}", DENOMS[d]),
                None => format!("{value}/{denom}"),
            };
            splits.push((
                refs[s.account % refs.len()],
                format!("{value}/{denom}"),
                quantity,
            ));
        }
        let borrowed: Vec<(AccountRef, &str, &str)> = splits
            .iter()
            .map(|(a, v, q)| (*a, v.as_str(), q.as_str()))
            .collect();
        let r = f.txn(
            &format!("2020-01-{:02}", t.day),
            &format!("T{i}"),
            COMMODITIES[t.currency],
            &borrowed,
        );
        if t.void {
            f.void(r, "generated");
        }
    }
    for (commodity, currency, num, d) in &g.prices {
        f.price(
            COMMODITIES[*commodity],
            COMMODITIES[*currency],
            "2020-02-01",
            &format!("{num}/{}", DENOMS[*d]),
        );
    }
    f
}

struct Ctx<'a> {
    commodities: &'a HashMap<CommodityId, Commodity>,
    accounts: HashMap<AccountId, &'a Account>,
}

impl TransactionContext for Ctx<'_> {
    fn commodity(&self, id: CommodityId) -> Option<&Commodity> {
        self.commodities.get(&id)
    }

    fn account(&self, id: AccountId) -> Option<&Account> {
        self.accounts.get(&id).copied()
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 200, ..ProptestConfig::default() })]

    #[test]
    fn ready_books_pass_domain_validation(g in gen_book()) {
        let CheckOutcome::Ready(book) = check(&fixture(&g)) else {
            return Ok(());
        };
        let commodities: HashMap<CommodityId, Commodity> =
            book.commodities.iter().map(|c| (c.id(), c.clone())).collect();
        for a in &book.accounts {
            prop_assert!(a.validate_fields(&commodities[&a.commodity]).is_ok());
        }
        let ctx = Ctx {
            commodities: &commodities,
            accounts: book.accounts.iter().map(|a| (a.id, a)).collect(),
        };
        for t in &book.transactions {
            prop_assert!(validate(t, &ctx).is_ok(), "{:?}", validate(t, &ctx));
        }
        for p in &book.prices {
            prop_assert!(validate_price(p, &commodities).is_ok());
        }
        let folder = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        let library = Library::new(SqliteBookFiles, Arc::new(SystemClock), Arc::new(RandomIds));
        let currency = book.report.suggested_currency.clone().unwrap_or_else(|| "EUR".into());
        let done = library.import_book(
            folder.path(),
            BookName::parse("Generated").unwrap(),
            &currency,
            NewEncryption::None,
            Origin::Import("gnucash".into()),
            *book,
            &ImportJob::new(),
            &PendingImports::new(state.path().join("pending")),
        );
        prop_assert!(done.is_ok(), "{:?}", done.err());
    }
}
