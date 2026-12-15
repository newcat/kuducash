//! Starting balances (FEAT-ACCOUNTS 4): the opening-balance account per currency, the
//! two-split starting-balance transaction, and editing them later (4.4). The setup flow
//! (FEAT-BOOK-CREATE) and the Add account dialog build them with the same helpers.

use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName, AccountTree};
use kuducash_domain::ids::{AccountId, CommodityId, TransactionId};
use kuducash_domain::money::Commodity;
use kuducash_domain::transaction::{self, ReconcileState, Transaction};
use rust_decimal::Decimal;

use crate::context::StoreContext;
use crate::history::{Change, EntityState, EntityType, Summary};
use crate::ports::{BookStore, StoreRead};
use crate::session::{
    BookSession, Committed, Outcome, SplitDraft, StartingBalanceLabels, StartingBalanceRow,
    TransactionDraft,
};
use crate::{AppError, Origin, summary};

/// What a command adds up as it goes: later steps of one command see the accounts and
/// currencies created by earlier ones.
pub(crate) struct Working {
    pub commodities: Vec<Commodity>,
    pub accounts: Vec<Account>,
    pub with_splits: Vec<AccountId>,
    pub default_currency: CommodityId,
    pub changes: Vec<Change>,
}

impl Working {
    pub fn load(r: &dyn StoreRead) -> Result<Working, AppError> {
        Ok(Working {
            commodities: r.commodities()?,
            accounts: r.accounts()?,
            with_splits: r.accounts_with_splits()?,
            default_currency: r.settings()?.default_currency,
            changes: Vec::new(),
        })
    }

    pub fn commodity(&self, id: CommodityId) -> Option<&Commodity> {
        self.commodities.iter().find(|c| c.id() == id)
    }

    /// Validates `account` against the tree so far and records its creation.
    pub fn add_account(&mut self, account: Account) -> Result<Account, AppError> {
        let commodity = self
            .commodity(account.commodity)
            .cloned()
            .ok_or(AppError::Store {
                code: "storage.not_found",
            })?;
        AccountTree::new(self.accounts.clone(), self.with_splits.clone())
            .validate_create(&account, &commodity)?;
        self.changes
            .push(Change::create(EntityState::Account(account.clone())));
        self.accounts.push(account.clone());
        Ok(account)
    }
}

/// Whether `account` may have a starting balance: an Asset or Liability account in a
/// currency (FEAT-ACCOUNTS 2.1; M6b plan, decision 2).
pub(crate) fn check_can_have_starting_balance(
    account: &Account,
    commodity: &Commodity,
) -> Result<(), AppError> {
    if !matches!(account.class, AccountClass::Asset | AccountClass::Liability) {
        return Err(AppError::StartingBalanceNotAllowed);
    }
    if !commodity.is_currency() {
        return Err(AppError::StartingBalanceNeedsCurrency);
    }
    Ok(())
}

fn is_opening(a: &Account) -> bool {
    a.class == AccountClass::Equity && a.kind == AccountKind::OpeningBalance
}

fn split(account: AccountId, amount: Decimal) -> SplitDraft {
    SplitDraft {
        id: None,
        account,
        value: amount,
        amount,
        memo: String::new(),
        action: None,
        reconcile: ReconcileState::NotReconciled,
    }
}

impl<S: BookStore> BookSession<S> {
    /// The opening-balance account for `commodity`, created on first use and named in
    /// the UI language, with the ISO code appended for currencies other than the book's
    /// default (FEAT-ACCOUNTS 4.2).
    pub(crate) fn opening_balance_account(
        &self,
        wk: &mut Working,
        commodity: &Commodity,
        labels: &StartingBalanceLabels,
    ) -> Result<AccountId, AppError> {
        if let Some(a) = wk
            .accounts
            .iter()
            .find(|a| is_opening(a) && a.commodity == commodity.id())
        {
            return Ok(a.id);
        }
        let name = if commodity.id() == wk.default_currency {
            labels.account_name.clone()
        } else {
            format!("{} ({})", labels.account_name, commodity.symbol())
        };
        let account = Account::new(
            AccountId::from_uuid(self.new_id()?),
            AccountName::parse(&name)?,
            AccountClass::Equity,
            Some(AccountKind::OpeningBalance),
            commodity,
            None,
        )?;
        Ok(wk.add_account(account)?.id)
    }

    /// Records the starting-balance transaction of `account` (already in `wk`): `balance`
    /// on the account and its negation on the opening-balance account. Zero adds nothing.
    pub(crate) fn add_starting_balance(
        &self,
        wk: &mut Working,
        account: &Account,
        balance: Decimal,
        as_of: Date,
        labels: &StartingBalanceLabels,
    ) -> Result<Option<TransactionId>, AppError> {
        if balance.is_zero() {
            return Ok(None);
        }
        let commodity = wk
            .commodity(account.commodity)
            .cloned()
            .ok_or(AppError::Store {
                code: "storage.not_found",
            })?;
        check_can_have_starting_balance(account, &commodity)?;
        let opening = self.opening_balance_account(wk, &commodity, labels)?;
        let draft = TransactionDraft {
            currency: commodity.id(),
            post_date: as_of,
            number: None,
            description: labels.description.clone(),
            notes: None,
            splits: vec![split(account.id, balance), split(opening, -balance)],
        };
        let txn = self.build_transaction(
            TransactionId::from_uuid(self.new_id()?),
            self.clock().now(),
            draft,
            None,
        )?;
        let ctx = StoreContext {
            commodities: wk.commodities.iter().map(|c| (c.id(), c.clone())).collect(),
            accounts: wk
                .accounts
                .iter()
                .filter(|a| a.id == account.id || a.id == opening)
                .map(|a| (a.id, a.clone()))
                .collect::<HashMap<_, _>>(),
        };
        transaction::validate(&txn, &ctx).map_err(AppError::Transaction)?;
        let id = txn.id;
        wk.changes
            .push(Change::create(EntityState::Transaction(txn)));
        wk.with_splits.extend([account.id, opening]);
        Ok(Some(id))
    }

    /// Every starting-balance transaction: exactly two splits, one of them in an
    /// opening-balance account (M6b plan, decision 4). Sorted by account name, then date.
    pub fn starting_balances(&self) -> Result<Vec<StartingBalanceRow>, AppError> {
        self.store().read(|r| {
            let accounts: HashMap<AccountId, Account> =
                r.accounts()?.into_iter().map(|a| (a.id, a)).collect();
            let opening: Vec<AccountId> = accounts
                .values()
                .filter(|a| is_opening(a))
                .map(|a| a.id)
                .collect();
            let ids = r.transactions_with_splits_in(&opening)?;
            let mut rows = Vec::new();
            for t in r.transactions(&ids)? {
                if let Some(row) = starting_row(&t, &accounts) {
                    rows.push(row);
                }
            }
            rows.sort_by_cached_key(|row| {
                (accounts.get(&row.account).map(|a| a.name.key()), row.date)
            });
            Ok(rows)
        })
    }

    /// Adds (`transaction` is `None`) or changes the starting balance of `account`. On a
    /// change, the transaction and split ids stay; an amount of zero removes it, and the
    /// result is then `None` (M6b plan, decision 4).
    pub fn set_starting_balance(
        &self,
        origin: Origin,
        account: AccountId,
        transaction: Option<TransactionId>,
        amount: Decimal,
        as_of: Date,
        labels: StartingBalanceLabels,
    ) -> Result<Committed<Option<TransactionId>>, AppError> {
        self.command(origin, "set_starting_balance", |w| {
            let mut wk = Working::load(w)?;
            let target = wk
                .accounts
                .iter()
                .find(|a| a.id == account)
                .cloned()
                .ok_or(AppError::NotFound {
                    entity: EntityType::Account,
                })?;
            let summary =
                Summary::new(summary::SET_STARTING_BALANCE).with("name", target.name.as_str());
            let Some(tid) = transaction else {
                if amount.is_zero() {
                    return Err(AppError::StartingBalanceZero);
                }
                let id = self.add_starting_balance(&mut wk, &target, amount, as_of, &labels)?;
                return Ok(Outcome {
                    summary,
                    value: id,
                    changes: wk.changes,
                });
            };
            let old = w.transaction(tid)?.ok_or(AppError::NotAStartingBalance)?;
            let by_id: HashMap<AccountId, Account> =
                wk.accounts.iter().map(|a| (a.id, a.clone())).collect();
            match starting_row(&old, &by_id) {
                Some(row) if row.account == account => {}
                _ => return Err(AppError::NotAStartingBalance),
            }
            if amount.is_zero() {
                let mut changes: Vec<Change> = w
                    .prices_for_transaction(tid)?
                    .into_iter()
                    .map(|p| Change::delete(EntityState::Price(p)))
                    .collect();
                changes.push(Change::delete(EntityState::Transaction(old)));
                return Ok(Outcome {
                    summary,
                    value: None,
                    changes,
                });
            }
            let mut new = old.clone();
            new.post_date = as_of;
            for s in &mut new.splits {
                let v = if s.account == account {
                    amount
                } else {
                    -amount
                };
                s.value = v;
                s.amount = v;
            }
            let (changes, ctx) = self.replace(w, old, &new)?;
            transaction::validate(&new, &ctx).map_err(AppError::Transaction)?;
            Ok(Outcome {
                summary,
                value: Some(tid),
                changes,
            })
        })
    }
}

/// The starting-balance row of `t`, if it is one.
fn starting_row(
    t: &Transaction,
    accounts: &HashMap<AccountId, Account>,
) -> Option<StartingBalanceRow> {
    if t.void.is_some() {
        return None;
    }
    let [a, b] = t.splits.as_slice() else {
        return None;
    };
    let opening = |id| accounts.get(&id).is_some_and(is_opening);
    let own = match (opening(a.account), opening(b.account)) {
        (true, false) => b,
        (false, true) => a,
        _ => return None,
    };
    Some(StartingBalanceRow {
        account: own.account,
        transaction: t.id,
        amount: own.amount,
        date: t.post_date,
    })
}
