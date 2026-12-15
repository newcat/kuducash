//! Transactions and splits (FEAT-IMPORT-GNUCASH 6), the problems of 9.3, and the totals
//! the written book is proved against (12.3).

use std::collections::{HashMap, HashSet};

use jiff::civil::Date;
use jiff::tz::Offset;
use jiff::{SignedDuration, Timestamp};
use kuducash_app::import::{
    AdjustmentKind, ExpectedTotals, ImportEnv, ImportError, ItemRef, ProblemKind, TextField,
};
use kuducash_app::statement::statement_eligible;
use kuducash_domain::account::Account;
use kuducash_domain::ids::{AccountId, CommodityId, SplitId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::transaction::{
    ReconcileState, Split, SplitOriginal, Transaction, TransactionContext, TransactionError,
    VoidRecord, unvoid, validate,
};
use rust_decimal::Decimal;

use super::account::AccountMap;
use super::amount::{AmountIssue, to_decimal};
use super::commodity::{CommodityMap, Resolved};
use super::text::shorten;
use super::{Collect, Scope, new_id};
use crate::raw::{GncBook, GncTransaction, Rational};

/// The KuduCash post date of a GnuCash timestamp: the UTC calendar date of the timestamp
/// plus 12 hours (6.3), independent of the machine's time zone.
#[must_use]
pub fn post_date(ts: Timestamp) -> Date {
    let shifted = ts.checked_add(SignedDuration::from_hours(12)).unwrap_or(ts);
    Offset::UTC.to_datetime(shifted).date()
}

pub(crate) struct Mapped {
    pub transactions: Vec<Transaction>,
    pub expected: ExpectedTotals,
    pub first_date: Option<Date>,
    pub last_date: Option<Date>,
}

struct Ctx<'a> {
    commodities: HashMap<CommodityId, &'a Commodity>,
    accounts: HashMap<AccountId, &'a Account>,
}

impl TransactionContext for Ctx<'_> {
    fn commodity(&self, id: CommodityId) -> Option<&Commodity> {
        self.commodities.get(&id).copied()
    }

    fn account(&self, id: AccountId) -> Option<&Account> {
        self.accounts.get(&id).copied()
    }
}

/// A problem of one transaction; each kind is reported once per transaction.
struct Found {
    kind: ProblemKind,
    account: Option<Vec<String>>,
    amount: Option<(Decimal, String)>,
}

fn issue_kind(issue: AmountIssue) -> ProblemKind {
    match issue {
        AmountIssue::Inexact => ProblemKind::Inexact,
        AmountIssue::TooManyDigits => ProblemKind::TooManyDigits,
        AmountIssue::BadDenominator => ProblemKind::MissingReference,
    }
}

pub(crate) fn map(
    book: &GncBook,
    scope: &Scope<'_>,
    commodities: &CommodityMap,
    accounts: &AccountMap,
    env: &ImportEnv<'_>,
    collect: &mut Collect,
) -> Result<Mapped, ImportError> {
    let ctx = Ctx {
        commodities: commodities.list.iter().map(|c| (c.id(), c)).collect(),
        accounts: accounts.accounts.iter().map(|a| (a.id, a)).collect(),
    };
    let mut out = Mapped {
        transactions: Vec::new(),
        expected: ExpectedTotals::default(),
        first_date: None,
        last_date: None,
    };
    let mut skipped = 0_u64;
    for t in &book.transactions {
        let date = t.post_date.map(post_date);
        let item = ItemRef::Transaction {
            date,
            description: t.description.clone(),
        };
        let without_effect = t.splits.is_empty()
            || (t.splits.len() == 1
                && t.splits[0].value.is_zero()
                && t.splits[0].quantity.is_zero());
        if without_effect {
            skipped += 1;
            collect.adjust(
                AdjustmentKind::EmptyTransactionSkipped,
                item,
                None,
                None,
                &t.guid,
            );
            continue;
        }
        if let Some(d) = date {
            out.first_date = Some(out.first_date.map_or(d, |f| f.min(d)));
            out.last_date = Some(out.last_date.map_or(d, |l| l.max(d)));
        }
        let mut found: Vec<Found> = Vec::new();
        match map_one(
            t,
            date,
            &item,
            scope,
            commodities,
            accounts,
            &ctx,
            env,
            collect,
            &mut found,
        )? {
            Some(txn) if found.is_empty() => out.transactions.push(txn),
            _ => {}
        }
        let mut seen: HashSet<&'static str> = HashSet::new();
        for f in found {
            if seen.insert(f.kind.code()) {
                collect.problem(f.kind, item.clone(), f.account, f.amount, &t.guid);
            }
        }
    }
    out.expected = expected(book, scope, commodities, accounts, skipped, collect);
    Ok(out)
}

/// Maps one transaction. Problems go to `found`; `None` when it can't be built at all,
/// or when its problems were already reported elsewhere (an unsupported currency, an
/// account left out).
#[allow(clippy::too_many_arguments)]
fn map_one(
    t: &GncTransaction,
    date: Option<Date>,
    item: &ItemRef,
    scope: &Scope<'_>,
    commodities: &CommodityMap,
    accounts: &AccountMap,
    ctx: &Ctx<'_>,
    env: &ImportEnv<'_>,
    collect: &mut Collect,
    found: &mut Vec<Found>,
) -> Result<Option<Transaction>, ImportError> {
    let missing = |found: &mut Vec<Found>, account: Option<Vec<String>>| {
        found.push(Found {
            kind: ProblemKind::MissingReference,
            account,
            amount: None,
        });
    };
    let Some(post) = date else {
        missing(found, None);
        return Ok(None);
    };
    let currency = match commodities.resolve(&t.currency) {
        Resolved::Ok(i) => commodities.get(i),
        Resolved::Unsupported => return Ok(None),
        Resolved::Missing => {
            missing(found, None);
            return Ok(None);
        }
    };
    if !currency.is_currency() {
        found.push(Found {
            kind: ProblemKind::CurrencyNotACurrency,
            account: None,
            amount: None,
        });
        return Ok(None);
    }
    let currency_scale = u32::from(currency.scale().get());

    let mut notes: Vec<String> = Vec::new();
    let mut splits = Vec::with_capacity(t.splits.len());
    let mut originals = Vec::with_capacity(t.splits.len());
    let mut originals_missing = false;
    let mut account_paths: Vec<Vec<String>> = Vec::new();
    let mut account_out = false;
    // Indexes in `splits` of the splits in accounts that statements can be imported into.
    let mut eligible: Vec<usize> = Vec::new();
    for s in &t.splits {
        let path = scope.path(&s.account);
        let Some(&(account, commodity)) = accounts.by_guid.get(&s.account) else {
            if scope.imported.contains(s.account.as_str()) {
                // The account itself has a reported problem.
                account_out = true;
            } else {
                missing(found, (!path.is_empty()).then(|| path.clone()));
            }
            continue;
        };
        let account_commodity = commodities.get(commodity);
        let amount_scale = u32::from(account_commodity.scale().get());
        let convert = |r: Rational, scale: u32, found: &mut Vec<Found>| {
            to_decimal(r, scale).map_err(|issue| {
                found.push(Found {
                    kind: issue_kind(issue),
                    account: Some(path.clone()),
                    amount: None,
                });
            })
        };
        let value = convert(s.value, currency_scale, found);
        let amount = convert(s.quantity, amount_scale, found);
        let account_name = path.last().cloned().unwrap_or_default();
        let memo = match shorten(&s.memo, 500) {
            None => s.memo.clone(),
            Some(short) => {
                notes.push(
                    env.texts
                        .note_line(TextField::SplitMemo, Some(&account_name), &s.memo),
                );
                collect.adjust(
                    AdjustmentKind::TextShortened(TextField::SplitMemo),
                    item.clone(),
                    Some(s.memo.clone()),
                    Some(short.clone()),
                    &s.guid,
                );
                short
            }
        };
        let action = match shorten(&s.action, 32) {
            None => s.action.clone(),
            Some(short) => {
                notes.push(env.texts.note_line(
                    TextField::SplitAction,
                    Some(&account_name),
                    &s.action,
                ));
                collect.adjust(
                    AdjustmentKind::TextShortened(TextField::SplitAction),
                    item.clone(),
                    Some(s.action.clone()),
                    Some(short.clone()),
                    &s.guid,
                );
                short
            }
        };
        let reconcile = match s.reconcile {
            'c' => ReconcileState::Cleared,
            'y' | 'f' => ReconcileState::Reconciled {
                on: match s.reconcile_date {
                    Some(ts) => post_date(ts),
                    None => {
                        collect.adjust(
                            AdjustmentKind::ReconcileDateMissing,
                            item.clone(),
                            None,
                            Some(post.to_string()),
                            &s.guid,
                        );
                        post
                    }
                },
            },
            _ => ReconcileState::NotReconciled,
        };
        let id = SplitId::from_uuid(new_id(env)?);
        if t.void_reason.is_some() {
            match (s.void_former_value, s.void_former_amount) {
                (Some(v), Some(q)) => {
                    let v = convert(v, currency_scale, found);
                    let q = convert(q, amount_scale, found);
                    if let (Ok(value), Ok(amount)) = (v, q) {
                        originals.push(SplitOriginal {
                            split: id,
                            value,
                            amount,
                        });
                    }
                }
                _ => originals_missing = true,
            }
        }
        account_paths.push(path.clone());
        let (Ok(value), Ok(amount)) = (value, amount) else {
            continue;
        };
        let bank_ref = bank_ref_of(s.online_id.as_deref(), item, &s.guid, collect);
        if ctx
            .accounts
            .get(&account)
            .is_some_and(|a| statement_eligible(a, account_commodity))
        {
            eligible.push(splits.len());
        }
        splits.push(Split {
            id,
            account,
            value,
            amount,
            memo,
            action: (!action.is_empty()).then_some(action),
            reconcile,
            bank_ref,
        });
    }
    if account_out || !found.is_empty() {
        return Ok(None);
    }
    // Older books keep the bank id on the transaction: it goes to the one split that a
    // statement could have created (FEAT-IMPORT-GNUCASH 6.2).
    if let [only] = eligible[..]
        && splits[only].bank_ref.is_none()
        && let Some(bank_ref) = bank_ref_of(t.online_id.as_deref(), item, &t.guid, collect)
    {
        splits[only].bank_ref = Some(bank_ref);
    }

    let number = match shorten(&t.num, 32) {
        None => t.num.clone(),
        Some(short) => {
            notes.insert(
                0,
                env.texts
                    .note_line(TextField::TransactionNumber, None, &t.num),
            );
            collect.adjust(
                AdjustmentKind::TextShortened(TextField::TransactionNumber),
                item.clone(),
                Some(t.num.clone()),
                Some(short.clone()),
                &t.guid,
            );
            short
        }
    };
    let description = match shorten(&t.description, 500) {
        None => t.description.clone(),
        Some(short) => {
            notes.insert(
                0,
                env.texts
                    .note_line(TextField::TransactionDescription, None, &t.description),
            );
            collect.adjust(
                AdjustmentKind::TextShortened(TextField::TransactionDescription),
                item.clone(),
                Some(t.description.clone()),
                Some(short.clone()),
                &t.guid,
            );
            short
        }
    };
    let entered_at = match t.entered {
        Some(ts) => ts,
        None => {
            collect.adjust(
                AdjustmentKind::EnteredAtMissing,
                item.clone(),
                None,
                None,
                &t.guid,
            );
            env.clock.now()
        }
    };
    let void = match &t.void_reason {
        None => None,
        Some(reason) => {
            let reason = if reason.trim().is_empty() {
                collect.adjust(
                    AdjustmentKind::VoidReasonEmpty,
                    item.clone(),
                    None,
                    Some(env.texts.voided_in_gnucash.clone()),
                    &t.guid,
                );
                env.texts.voided_in_gnucash.clone()
            } else {
                reason.clone()
            };
            if originals_missing {
                collect.adjust(
                    AdjustmentKind::VoidOriginalsMissing,
                    item.clone(),
                    None,
                    None,
                    &t.guid,
                );
                originals = splits
                    .iter()
                    .map(|s| SplitOriginal {
                        split: s.id,
                        value: Decimal::ZERO,
                        amount: Decimal::ZERO,
                    })
                    .collect();
            }
            Some(VoidRecord {
                reason,
                voided_at: env.clock.now(),
                originals,
            })
        }
    };
    let mut all_notes: Vec<String> = t.notes.iter().filter(|n| !n.is_empty()).cloned().collect();
    all_notes.append(&mut notes);
    let txn = Transaction {
        id: TransactionId::from_uuid(new_id(env)?),
        currency: currency.id(),
        post_date: post,
        entered_at,
        number: (!number.is_empty()).then_some(number),
        description,
        notes: (!all_notes.is_empty()).then(|| all_notes.join("\n")),
        splits,
        void,
    };

    // Every rule of DOM-TRANSACTION, by the domain itself; a voided transaction's
    // originals must pass them too (6.7).
    let mut errors = validate(&txn, ctx).err().unwrap_or_default();
    if txn.void.is_some() {
        match unvoid(&txn) {
            Ok(restored) => errors.extend(validate(&restored, ctx).err().unwrap_or_default()),
            Err(e) => errors.push(e),
        }
    }
    let code = currency.symbol().to_owned();
    let unbalanced = errors
        .iter()
        .any(|e| matches!(e, TransactionError::Unbalanced { .. }));
    for e in errors {
        let at = |split: usize| account_paths.get(split).cloned();
        let split_amount = |split: usize| {
            txn.splits
                .get(split)
                .map(|s| (s.amount, commodity_code(ctx, s.account)))
        };
        let (kind, account, amount) = match e {
            TransactionError::Unbalanced { imbalance } => {
                let off = imbalance.abs();
                (
                    ProblemKind::Unbalanced {
                        off,
                        currency: code.clone(),
                    },
                    at(0),
                    Some((off, code.clone())),
                )
            }
            // A single split with a value that isn't zero is reported as unbalanced.
            TransactionError::TooFewSplits if unbalanced => continue,
            TransactionError::TooFewSplits => (
                ProblemKind::Unbalanced {
                    off: Decimal::ZERO,
                    currency: code.clone(),
                },
                at(0),
                None,
            ),
            TransactionError::CurrencyNotACurrency => {
                (ProblemKind::CurrencyNotACurrency, None, None)
            }
            TransactionError::AmountNotEqualValue { split } => (
                ProblemKind::AmountDiffersFromValue,
                at(split),
                split_amount(split),
            ),
            TransactionError::InconsistentSigns { split } => {
                (ProblemKind::OppositeSigns, at(split), split_amount(split))
            }
            TransactionError::ValuePrecision { split }
            | TransactionError::AmountPrecision { split } => {
                (ProblemKind::Inexact, at(split), None)
            }
            TransactionError::Overflow => (ProblemKind::TooManyDigits, None, None),
            TransactionError::PostDateOutOfRange => (ProblemKind::PostDateOutOfRange, None, None),
            // The rest means a damaged file (or splits voided with values left in them).
            _ => (ProblemKind::MissingReference, None, None),
        };
        found.push(Found {
            kind,
            account,
            amount,
        });
    }
    Ok(Some(txn))
}

/// A GnuCash `online_id` as a bank reference: empty means none; over 255 characters is
/// shortened with an adjustment.
fn bank_ref_of(
    online_id: Option<&str>,
    item: &ItemRef,
    guid: &str,
    collect: &mut Collect,
) -> Option<String> {
    let id = online_id.map(str::trim).filter(|id| !id.is_empty())?;
    Some(match shorten(id, 255) {
        None => id.to_owned(),
        Some(short) => {
            collect.adjust(
                AdjustmentKind::BankRefShortened,
                item.clone(),
                None,
                None,
                guid,
            );
            short
        }
    })
}

fn commodity_code(ctx: &Ctx<'_>, account: AccountId) -> String {
    ctx.accounts
        .get(&account)
        .and_then(|a| ctx.commodities.get(&a.commodity))
        .map(|c| c.symbol().to_owned())
        .unwrap_or_default()
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

/// `a + b` for reduced rationals with positive denominators, or `None` on overflow.
fn add(a: (i128, i128), b: (i128, i128)) -> Option<(i128, i128)> {
    let g = gcd(a.1, b.1).max(1);
    let lcm = (a.1 / g).checked_mul(b.1)?;
    let num =
        a.0.checked_mul(lcm / a.1)?
            .checked_add(b.0.checked_mul(lcm / b.1)?)?;
    let r = gcd(num, lcm).max(1);
    Some((num / r, lcm / r))
}

/// Each imported account's own balance, computed from the GnuCash quantities alone
/// (12.3): exact rational sums, converted once at the account commodity's scale.
fn expected(
    book: &GncBook,
    scope: &Scope<'_>,
    commodities: &CommodityMap,
    accounts: &AccountMap,
    skipped: u64,
    collect: &mut Collect,
) -> ExpectedTotals {
    let mut sums: HashMap<&str, Option<(i128, i128)>> = accounts
        .by_guid
        .keys()
        .map(|g| (g.as_str(), Some((0, 1))))
        .collect();
    for t in &book.transactions {
        for s in &t.splits {
            if s.quantity.denom <= 0 {
                continue;
            }
            if let Some(sum) = sums.get_mut(s.account.as_str()) {
                *sum = sum.and_then(|acc| {
                    add(
                        acc,
                        (i128::from(s.quantity.num), i128::from(s.quantity.denom)),
                    )
                });
            }
        }
    }
    let mut balances = Vec::with_capacity(sums.len());
    for (guid, sum) in sums {
        let (id, commodity) = accounts.by_guid[guid];
        let scale = u32::from(commodities.get(commodity).scale().get());
        let decimal = match sum {
            Some((num, denom)) => match (i64::try_from(num), i64::try_from(denom)) {
                (Ok(num), Ok(denom)) => to_decimal(Rational { num, denom }, scale),
                _ => Err(AmountIssue::TooManyDigits),
            },
            None => Err(AmountIssue::TooManyDigits),
        };
        match decimal {
            Ok(d) => balances.push((id, d)),
            // The transactions report their inexact amounts.
            Err(AmountIssue::Inexact | AmountIssue::BadDenominator) => {}
            Err(AmountIssue::TooManyDigits) => collect.problem(
                ProblemKind::TooManyDigits,
                ItemRef::Account {
                    path: scope.path(guid),
                },
                None,
                None,
                guid,
            ),
        }
    }
    balances.sort_by_key(|(id, _)| *id);
    ExpectedTotals {
        balances,
        transactions: (book.transactions.len() as u64).saturating_sub(skipped),
    }
}
