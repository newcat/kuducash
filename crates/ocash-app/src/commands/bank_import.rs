//! The `import_bank_file` command (FEAT-IMPORT-BANK 7): the ready lines of a reviewed
//! statement become transactions and matches in one atomic, undoable write.

use std::fmt;

use jiff::civil::Date;
use ocash_domain::account::CsvLayout;
use ocash_domain::ids::{AccountId, SplitId};
use ocash_domain::text::char_len;
use ocash_domain::transaction::{self, ReconcileState, Transaction};
use rust_decimal::Decimal;

use crate::history::{Change, EntityState, EntityType, Summary};
use crate::session::{BookSession, Committed, Outcome, SplitDraft, TransactionDraft};
use crate::statement::LineId;
use crate::{AppError, Origin, summary};

/// The longest account number `statement_ref` holds (DOM-ACCOUNT).
const MAX_STATEMENT_REF: usize = 64;

/// A ready New line: a transaction to create.
#[derive(Clone, PartialEq, Eq)]
pub struct NewLine {
    pub line: LineId,
    pub date: Date,
    pub description: String,
    pub number: Option<String>,
    pub notes: Option<String>,
    /// The memo of the target account's split.
    pub memo: String,
    /// Debit-positive from the target account.
    pub amount: Decimal,
    pub bank_ref: Option<String>,
    pub category: AccountId,
    /// The user included a line whose reference the file used before: skip the check
    /// that no split of the account has it yet.
    pub ref_may_repeat: bool,
}

/// What "Use the bank's" copies. A field the file doesn't provide (`None`, or an empty
/// text) keeps the existing value.
#[derive(Clone, PartialEq, Eq)]
pub struct BankFields {
    pub date: Date,
    pub description: String,
    pub number: Option<String>,
    pub memo: String,
    pub notes: Option<String>,
}

/// A ready Match line: an existing split to mark.
#[derive(Clone, PartialEq, Eq)]
pub struct MatchLine {
    pub line: LineId,
    pub split: SplitId,
    /// The matched transaction as the review saw it; any difference refuses the import.
    pub expected: Transaction,
    pub use_bank: Option<BankFields>,
    pub bank_ref: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct BankImportPlan {
    pub account: AccountId,
    /// The account number the file names, stored on the account (1.5).
    pub statement_ref: Option<String>,
    /// The CSV layout the lines were read with, stored on the account (FEAT-IMPORT-CSV 5.1).
    pub csv_layout: Option<CsvLayout>,
    pub new_lines: Vec<NewLine>,
    pub matches: Vec<MatchLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankImportDone {
    pub added: u64,
    pub matched: u64,
    /// The target account's split of every transaction created, in plan order.
    pub created_splits: Vec<SplitId>,
}

// File content never appears in logs or errors: Debug shows ids and counts.

impl fmt::Debug for NewLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewLine")
            .field("line", &self.line)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for BankFields {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BankFields([redacted])")
    }
}

impl fmt::Debug for MatchLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MatchLine")
            .field("line", &self.line)
            .field("split", &self.split)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for BankImportPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BankImportPlan")
            .field("account", &self.account)
            .field("new_lines", &self.new_lines.len())
            .field("matches", &self.matches.len())
            .finish_non_exhaustive()
    }
}

impl<S: crate::ports::BookStore> BookSession<S> {
    /// Imports the ready lines of a reviewed statement (FEAT-IMPORT-BANK 7.1): creates a
    /// transaction for every new line, applies every match, and stores the statement's
    /// account number. One history entry; undo reverts it all.
    pub fn import_bank_file(
        &self,
        origin: Origin,
        plan: BankImportPlan,
    ) -> Result<Committed<BankImportDone>, AppError> {
        self.command(origin, "import_bank_file", |w| {
            let account = w
                .accounts_by_id(&[plan.account])?
                .into_iter()
                .next()
                .ok_or(AppError::NotFound {
                    entity: EntityType::Account,
                })?;
            let mut changed: Vec<LineId> = Vec::new();

            // A split of the account now carries a reference a line brings (7.4).
            let mut wanted: Vec<(LineId, &str)> = plan
                .new_lines
                .iter()
                .filter(|n| !n.ref_may_repeat)
                .filter_map(|n| Some((n.line, n.bank_ref.as_deref()?)))
                .collect();
            wanted.extend(
                plan.matches
                    .iter()
                    .filter_map(|m| Some((m.line, m.bank_ref.as_deref()?))),
            );
            if !wanted.is_empty() {
                let refs: Vec<String> = wanted.iter().map(|(_, r)| (*r).to_owned()).collect();
                let found = w.bank_refs_in(account.id, &refs)?;
                changed.extend(
                    wanted
                        .iter()
                        .filter(|(_, r)| found.contains(*r))
                        .map(|(l, _)| *l),
                );
            }

            // Every matched transaction must still be what the review saw. Two lines may
            // match two splits of one transaction, so edits accumulate per transaction.
            let mut edits: Vec<(Transaction, Transaction)> = Vec::new();
            for m in &plan.matches {
                let index = match edits.iter().position(|(o, _)| o.id == m.expected.id) {
                    Some(i) => i,
                    None => match w.transaction(m.expected.id)? {
                        Some(stored) if stored == m.expected => {
                            edits.push((stored.clone(), stored));
                            edits.len() - 1
                        }
                        _ => {
                            changed.push(m.line);
                            continue;
                        }
                    },
                };
                let working = &mut edits[index].1;
                let Some(split) = working.splits.iter_mut().find(|s| s.id == m.split) else {
                    changed.push(m.line);
                    continue;
                };
                split.bank_ref.clone_from(&m.bank_ref);
                if split.reconcile == ReconcileState::NotReconciled {
                    split.reconcile = ReconcileState::Cleared;
                }
                if let Some(bank) = &m.use_bank {
                    if !bank.memo.is_empty() {
                        split.memo.clone_from(&bank.memo);
                    }
                    working.post_date = bank.date;
                    if !bank.description.is_empty() {
                        working.description.clone_from(&bank.description);
                    }
                    if bank.number.is_some() {
                        working.number.clone_from(&bank.number);
                    }
                    if bank.notes.is_some() {
                        working.notes.clone_from(&bank.notes);
                    }
                }
            }
            if !changed.is_empty() {
                changed.sort();
                changed.dedup();
                return Err(AppError::StatementChanged { lines: changed });
            }

            let mut changes = Vec::new();
            let mut created_splits = Vec::with_capacity(plan.new_lines.len());
            for n in &plan.new_lines {
                let draft = TransactionDraft {
                    currency: account.commodity,
                    post_date: n.date,
                    number: n.number.clone(),
                    description: n.description.clone(),
                    notes: n.notes.clone(),
                    splits: vec![
                        SplitDraft {
                            id: None,
                            account: account.id,
                            value: n.amount,
                            amount: n.amount,
                            memo: n.memo.clone(),
                            action: None,
                            reconcile: ReconcileState::Cleared,
                        },
                        SplitDraft {
                            id: None,
                            account: n.category,
                            value: -n.amount,
                            amount: -n.amount,
                            memo: String::new(),
                            action: None,
                            reconcile: ReconcileState::NotReconciled,
                        },
                    ],
                };
                let (txn, c, _) = self.new_transaction_with(w, draft, |t| {
                    t.splits[0].bank_ref.clone_from(&n.bank_ref);
                })?;
                created_splits.push(txn.splits[0].id);
                changes.extend(c);
            }
            for (old, new) in edits {
                let (c, ctx) = self.replace(w, old, &new)?;
                transaction::validate(&new, &ctx).map_err(AppError::Transaction)?;
                changes.extend(c);
            }
            // The account number and the CSV layout are remembered in one account change.
            let mut updated = account.clone();
            if let Some(r) = plan.statement_ref.as_deref()
                && !r.is_empty()
                && char_len(r) <= MAX_STATEMENT_REF
            {
                updated.statement_ref = Some(r.to_owned());
            }
            if let Some(layout) = &plan.csv_layout {
                layout.validate().map_err(|_| AppError::InvalidRequest {
                    code: "csv.layout_invalid",
                })?;
                updated.csv_layout = Some(layout.clone());
            }
            if updated != account {
                changes.push(Change::update(
                    EntityState::Account(account.clone()),
                    EntityState::Account(updated),
                ));
            }
            let done = BankImportDone {
                added: plan.new_lines.len() as u64,
                matched: plan.matches.len() as u64,
                created_splits,
            };
            Ok(Outcome {
                summary: Summary::new(summary::IMPORT_BANK_FILE)
                    .with("count", done.added.to_string())
                    .with("account", account.name.as_str())
                    .with("matched", done.matched.to_string()),
                value: done,
                changes,
            })
        })
    }
}
