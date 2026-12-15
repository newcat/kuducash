//! What the account dialogs ask instead of copying the rules (M6b plan, decision 6):
//! an account's usage, the valid targets for moving it or its contents, and whether a
//! name is free among siblings.

use std::collections::HashSet;

use jiff::civil::Date;
use kuducash_domain::account::{
    Account, AccountClass, AccountName, AccountTree, plain_display, total_balance,
};
use kuducash_domain::ids::AccountId;
use kuducash_domain::money::Money;

use crate::AppError;
use crate::history::EntityType;
use crate::ports::{BookStore, StoreRead};
use crate::session::BookSession;

/// How much an account holds (FEAT-ACCOUNTS 2.3, 6.2, 7.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountUsage {
    /// Distinct transactions with a split in the account itself.
    pub transactions: u64,
    /// Direct sub-accounts.
    pub children: u64,
    /// The total including descendants as of the given day, per commodity, in plain
    /// signs, without zero amounts.
    pub balances: Vec<Money>,
}

/// What an account's targets are for.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum TargetPurpose {
    /// New parents of the account (FEAT-ACCOUNTS 5).
    Parent,
    /// Accounts that can take its splits when it is deleted (7.2).
    Transactions,
    /// New parents of its sub-accounts when it is deleted (7.2).
    Children,
    /// Categories that can take a reconciliation adjustment (FEAT-RECONCILE 5.3): Income
    /// and Expense, not groups, in the account's commodity.
    ReconcileAdjustment,
}

fn not_found() -> AppError {
    AppError::NotFound {
        entity: EntityType::Account,
    }
}

/// The account and every account below a hidden one (DOM-ACCOUNT rule 12).
fn hidden_set(accounts: &[Account], tree: &AccountTree) -> HashSet<AccountId> {
    let mut out = HashSet::new();
    for a in accounts.iter().filter(|a| a.hidden) {
        out.insert(a.id);
        out.extend(tree.descendants(a.id));
    }
    out
}

/// The valid targets of `id` for `purpose` among `accounts`.
pub(crate) fn targets(
    accounts: &[Account],
    id: AccountId,
    purpose: TargetPurpose,
) -> Result<Vec<AccountId>, AppError> {
    let tree = AccountTree::new(accounts.to_vec(), []);
    let me = tree.get(id).ok_or_else(not_found)?;
    let mut excluded: HashSet<AccountId> = tree.descendants(id).into_iter().collect();
    excluded.insert(id);
    excluded.extend(hidden_set(accounts, &tree));
    Ok(accounts
        .iter()
        .filter(|a| !excluded.contains(&a.id))
        .filter(|a| match purpose {
            TargetPurpose::Parent | TargetPurpose::Children => a.class == me.class,
            TargetPurpose::Transactions => a.commodity == me.commodity && !a.placeholder,
            TargetPurpose::ReconcileAdjustment => {
                a.commodity == me.commodity
                    && !a.placeholder
                    && matches!(a.class, AccountClass::Income | AccountClass::Expense)
            }
        })
        .map(|a| a.id)
        .collect())
}

impl<S: BookStore> BookSession<S> {
    /// How much `id` holds, with balances as of `today`.
    pub fn account_usage(&self, id: AccountId, today: Date) -> Result<AccountUsage, AppError> {
        self.store().read(|r: &dyn StoreRead| {
            let accounts = r.accounts()?;
            let tree = AccountTree::new(accounts.clone(), []);
            let me = tree.get(id).ok_or_else(not_found)?;
            let own = r.own_balances_as_of(today)?;
            let totals = total_balance(&tree, id, &own).map_err(AppError::Money)?;
            Ok(AccountUsage {
                transactions: r.transaction_count(id)?,
                children: tree.children(Some(id)).len() as u64,
                balances: totals
                    .into_iter()
                    .filter(|(_, amount)| !amount.is_zero())
                    .map(|(c, amount)| Money::new(plain_display(me.class, amount), c))
                    .collect(),
            })
        })
    }

    /// The valid targets of `id` for `purpose` (M6b plan, decision 6).
    pub fn account_targets(
        &self,
        id: AccountId,
        purpose: TargetPurpose,
    ) -> Result<Vec<AccountId>, AppError> {
        self.store().read(|r| targets(&r.accounts()?, id, purpose))
    }

    /// Whether `name` is free below `parent`, ignoring the account `except` (DOM-ACCOUNT
    /// rule 6: case-insensitive, NFC).
    pub fn account_name_free(
        &self,
        parent: Option<AccountId>,
        name: &AccountName,
        except: Option<AccountId>,
    ) -> Result<bool, AppError> {
        let key = name.key();
        self.store().read(|r| {
            Ok(!r
                .accounts()?
                .iter()
                .any(|a| a.parent == parent && Some(a.id) != except && a.name.key() == key))
        })
    }
}
