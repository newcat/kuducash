//! QuickFill: description suggestions and the fields they copy (FEAT-REGISTER 6, M7b
//! plan decision 6).

use std::cmp::Reverse;

use kuducash_domain::ids::AccountId;
use kuducash_domain::text::search_key;

use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, StoreRead};
use crate::queries::entry::{EntryForm, transaction_to_form};
use crate::queries::sidebar::SignMode;
use crate::session::BookSession;

/// The most suggestions shown (FEAT-REGISTER 6.1).
pub const MAX_SUGGESTIONS: u8 = 8;

/// Whether every word of `query` starts some word of `text`, in any order. Both are
/// already folded with `search_key`.
fn words_match(query: &[&str], text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    query.iter().all(|q| words.iter().any(|w| w.starts_with(q)))
}

/// The form of the source transaction, copied for a new entry: no transaction, split
/// ids, number or reconcile states (FEAT-REGISTER 6.2).
fn copied(mut form: EntryForm, account: AccountId) -> EntryForm {
    form.transaction = None;
    form.number = None;
    form.account = account;
    for l in &mut form.lines {
        l.split = None;
    }
    form
}

fn account_of(
    r: &dyn StoreRead,
    id: AccountId,
) -> Result<kuducash_domain::account::Account, AppError> {
    r.accounts_by_id(&[id])?
        .into_iter()
        .next()
        .ok_or(AppError::NotFound {
            entity: EntityType::Account,
        })
}

impl<S: BookStore> BookSession<S> {
    /// Previous descriptions matching `query` by word prefix, ignoring case and accents:
    /// one equal to `query` first, then those used in `account`, then by uses, then the
    /// most recent.
    pub fn description_suggestions(
        &self,
        account: AccountId,
        query: &str,
        limit: u8,
    ) -> Result<Vec<String>, AppError> {
        let folded = search_key(query);
        let words: Vec<&str> = folded.split_whitespace().collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let limit = usize::from(limit.clamp(1, MAX_SUGGESTIONS));
        self.store().read(|r| {
            let mut hits: Vec<_> = r
                .description_stats(account)?
                .into_iter()
                .filter_map(|s| {
                    let key = search_key(&s.description);
                    words_match(&words, &key).then_some((s, key))
                })
                .collect();
            // What was typed in full comes first: Tab takes the first suggestion, and must
            // not turn "Rent" into a more frequent "Rent garage" (final review).
            let exact = |key: &str| key.split_whitespace().eq(words.iter().copied());
            hits.sort_by(|(a, ka), (b, kb)| {
                (
                    Reverse(exact(ka)),
                    Reverse(a.in_account),
                    Reverse(a.uses),
                    Reverse(&a.last),
                    ka,
                )
                    .cmp(&(
                        Reverse(exact(kb)),
                        Reverse(b.in_account),
                        Reverse(b.uses),
                        Reverse(&b.last),
                        kb,
                    ))
            });
            Ok(hits
                .into_iter()
                .take(limit)
                .map(|(s, _)| s.description)
                .collect())
        })
    }

    /// The fields to copy for `description`: from its most recent use in `account`, or
    /// else from its most recent use anywhere, seen from that transaction's first split
    /// in an account of the same class. `None` when there is no such source.
    pub fn quickfill(
        &self,
        account: AccountId,
        sign: SignMode,
        description: &str,
    ) -> Result<Option<EntryForm>, AppError> {
        self.store().read(|r| {
            if let Some(id) = r.latest_with_description(description, Some(account))? {
                let Some(txn) = r.transaction(id)? else {
                    return Ok(None);
                };
                let view = transaction_to_form(r, &txn, account, sign)?;
                return Ok(Some(copied(view.form, account)));
            }
            let Some(id) = r.latest_with_description(description, None)? else {
                return Ok(None);
            };
            let Some(txn) = r.transaction(id)? else {
                return Ok(None);
            };
            let class = account_of(r, account)?.class;
            let mut ids: Vec<AccountId> = txn.splits.iter().map(|s| s.account).collect();
            ids.dedup();
            let accounts = r.accounts_by_id(&ids)?;
            let stand_in = txn.splits.iter().find(|s| {
                accounts
                    .iter()
                    .any(|a| a.id == s.account && a.class == class)
            });
            let Some(stand_in) = stand_in else {
                return Ok(None);
            };
            let view = transaction_to_form(r, &txn, stand_in.account, sign)?;
            Ok(Some(copied(view.form, account)))
        })
    }
}
