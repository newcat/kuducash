//! Mapping a raw GnuCash book to ocash's import model (FEAT-IMPORT-GNUCASH 4–10). One
//! mapping serves both formats, so they give identical results (3.4). The mapping only
//! builds entities through their domain constructors and validators, so a ready check
//! never fails at write time (12.2).

pub(crate) mod account;
pub mod amount;
pub(crate) mod commodity;
pub mod defaults;
pub(crate) mod price;
pub mod text;
pub mod transaction;

use std::collections::{HashMap, HashSet};

use jiff::civil::Date;
use ocash_app::import::{
    Adjustment, AdjustmentKind, CheckOutcome, ForeignFormat, ImportCounts, ImportEnv, ImportError,
    ImportJob, ImportPhase, ImportReport, ImportedBook, ItemRef, NotImportedKind, Problem,
    ProblemKind,
};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::raw::{GncAccount, GncBook};

/// The hidden sort key of a list entry (plan decision 1): date or full name, then the
/// GnuCash GUID as a tie-break.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    date: Option<Date>,
    name: String,
    guid: String,
}

fn key_of(item: &ItemRef, guid: &str) -> Key {
    let (date, name) = match item {
        ItemRef::Account { path } => (None, path.join("\u{1f}")),
        ItemRef::Transaction { date, description } => (*date, description.clone()),
        ItemRef::Security { namespace, symbol } => (None, format!("{namespace}\u{1f}{symbol}")),
        ItemRef::Price {
            commodity,
            currency,
            date,
        } => (Some(*date), format!("{commodity}\u{1f}{currency}")),
        ItemRef::Commodity { code } => (None, code.clone()),
        ItemRef::Book => (None, String::new()),
    };
    Key {
        date,
        name,
        guid: guid.to_owned(),
    }
}

/// Collects adjustments and problems while mapping.
#[derive(Default)]
pub(crate) struct Collect {
    adjustments: Vec<(Adjustment, Key)>,
    problems: Vec<(Problem, Key)>,
}

impl Collect {
    pub(crate) fn adjust(
        &mut self,
        kind: AdjustmentKind,
        item: ItemRef,
        from: Option<String>,
        to: Option<String>,
        guid: &str,
    ) {
        let key = key_of(&item, guid);
        self.adjustments.push((
            Adjustment {
                kind,
                item,
                from,
                to,
            },
            key,
        ));
    }

    pub(crate) fn problem(
        &mut self,
        kind: ProblemKind,
        item: ItemRef,
        account: Option<Vec<String>>,
        amount: Option<(Decimal, String)>,
        guid: &str,
    ) {
        let key = key_of(&item, guid);
        self.problems.push((
            Problem {
                kind,
                item,
                account,
                amount,
            },
            key,
        ));
    }

    fn finish(mut self) -> (Vec<Adjustment>, Vec<Problem>) {
        self.adjustments
            .sort_by(|(a, ka), (b, kb)| (a.kind, ka).cmp(&(b.kind, kb)));
        self.problems
            .sort_by(|(a, ka), (b, kb)| (a.kind.rank(), ka).cmp(&(b.kind.rank(), kb)));
        (
            self.adjustments.into_iter().map(|(a, _)| a).collect(),
            self.problems.into_iter().map(|(p, _)| p).collect(),
        )
    }
}

/// Which GnuCash accounts are imported, and how to find them.
pub(crate) struct Scope<'a> {
    pub by_guid: HashMap<&'a str, &'a GncAccount>,
    pub imported: HashSet<&'a str>,
}

impl<'a> Scope<'a> {
    fn new(book: &'a GncBook) -> Scope<'a> {
        let by_guid: HashMap<&str, &GncAccount> =
            book.accounts.iter().map(|a| (a.guid.as_str(), a)).collect();
        let mut template: HashSet<&str> = HashSet::new();
        if let Some(root) = &book.template_root {
            template.insert(root.as_str());
            loop {
                let before = template.len();
                for a in &book.accounts {
                    if a.parent.as_deref().is_some_and(|p| template.contains(p)) {
                        template.insert(a.guid.as_str());
                    }
                }
                if template.len() == before {
                    break;
                }
            }
        }
        let imported = book
            .accounts
            .iter()
            .filter(|a| {
                !template.contains(a.guid.as_str())
                    && book.root.as_deref() != Some(a.guid.as_str())
                    && a.kind != "ROOT"
            })
            .map(|a| a.guid.as_str())
            .collect();
        Scope { by_guid, imported }
    }

    /// The account's full name in GnuCash, without the root (cycles are cut).
    pub fn path(&self, guid: &str) -> Vec<String> {
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        let mut current = Some(guid);
        while let Some(g) = current {
            if !seen.insert(g) {
                break;
            }
            let Some(a) = self.by_guid.get(g) else {
                break;
            };
            if a.kind == "ROOT" {
                break;
            }
            names.push(a.name.clone());
            current = a.parent.as_deref();
        }
        names.reverse();
        names
    }
}

/// A new UUIDv7 from the environment.
pub(crate) fn new_id(env: &ImportEnv<'_>) -> Result<Uuid, ImportError> {
    env.ids
        .new_uuid(env.clock.now())
        .map_err(|_| ImportError::Unreadable)
}

fn phase(job: &ImportJob, phase: ImportPhase) -> Result<(), ImportError> {
    job.set_phase(phase).map_err(|_| ImportError::Cancelled)
}

/// Checks a raw book: ready with the entities to write, or blocked with every problem.
pub fn map(
    book: &GncBook,
    file_name: &str,
    format: ForeignFormat,
    env: &ImportEnv<'_>,
    job: &ImportJob,
) -> Result<CheckOutcome, ImportError> {
    phase(job, ImportPhase::Checking)?;
    let scope = Scope::new(book);
    let mut collect = Collect::default();
    let commodities = commodity::map(book, &scope, env, &mut collect)?;
    let accounts = account::map(book, &scope, &commodities, env, &mut collect)?;
    let mapped = transaction::map(book, &scope, &commodities, &accounts, env, &mut collect)?;
    let prices = price::map(book, &commodities, env, &mut collect)?;
    let not_imported = not_imported(book, &scope);
    let suggested_currency =
        defaults::suggested_currency(&commodities.list, &accounts.accounts, &mapped.transactions);
    job.cancel_flag()
        .is_cancelled()
        .then_some(())
        .map_or(Ok(()), |()| Err(ImportError::Cancelled))?;

    let counts = ImportCounts {
        accounts: accounts
            .accounts
            .iter()
            .filter(|a| !is_category(a.class))
            .count() as u64,
        categories: accounts
            .accounts
            .iter()
            .filter(|a| is_category(a.class))
            .count() as u64,
        securities: commodities.list.iter().filter(|c| !c.is_currency()).count() as u64,
        transactions: mapped.expected.transactions,
        prices: prices.len() as u64,
        first_date: mapped.first_date,
        last_date: mapped.last_date,
    };
    let (adjustments, problems) = collect.finish();
    let report = ImportReport {
        file_name: file_name.to_owned(),
        format,
        imported_at: None,
        counts,
        suggested_name: defaults::suggested_name(file_name),
        suggested_currency,
        adjustments,
        not_imported,
        split_action_as_number: book.split_action_as_number,
        may_be_open: book.locked,
        balances_checked: None,
    };
    if !problems.is_empty() {
        return Ok(CheckOutcome::Blocked {
            problems,
            report: Box::new(report),
        });
    }
    Ok(CheckOutcome::Ready(Box::new(ImportedBook {
        commodities: commodities.list,
        accounts: accounts.accounts,
        transactions: mapped.transactions,
        prices,
        expected: mapped.expected,
        report,
    })))
}

/// The kinds of GnuCash data left behind, with their counts (10; plan decision 5).
fn not_imported(book: &GncBook, scope: &Scope<'_>) -> Vec<(NotImportedKind, u64)> {
    let n = book.not_imported;
    let accounts = book
        .accounts
        .iter()
        .filter(|a| scope.imported.contains(a.guid.as_str()));
    let count = |f: &dyn Fn(&GncAccount) -> bool| accounts.clone().filter(|a| f(a)).count() as u64;
    let links = count(&|a| a.slots.has_link)
        + book.transactions.iter().filter(|t| t.has_link).count() as u64;
    let online = count(&|a| a.slots.has_online)
        + book.transactions.iter().filter(|t| t.has_online).count() as u64
        + book
            .transactions
            .iter()
            .flat_map(|t| &t.splits)
            .filter(|s| s.has_online)
            .count() as u64;
    let quotes = book.commodities.iter().filter(|c| c.quote_settings).count() as u64;
    [
        (NotImportedKind::Scheduled, n.scheduled),
        (NotImportedKind::Budgets, n.budgets),
        (NotImportedKind::Business, n.business),
        (NotImportedKind::Lots, n.lots),
        (NotImportedKind::Links, links),
        (NotImportedKind::Online, online),
        (
            NotImportedKind::AccountOptions,
            count(&|a| a.slots.has_options),
        ),
        (NotImportedKind::QuoteSettings, quotes),
        (NotImportedKind::BookOptions, n.book_options),
        (NotImportedKind::ReportSettings, n.report_settings),
    ]
    .into_iter()
    .filter(|(_, count)| *count > 0)
    .collect()
}

fn is_category(class: ocash_domain::account::AccountClass) -> bool {
    matches!(
        class,
        ocash_domain::account::AccountClass::Income | ocash_domain::account::AccountClass::Expense
    )
}
