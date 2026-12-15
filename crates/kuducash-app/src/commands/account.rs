//! Account commands (DOM-ACCOUNT).

use kuducash_domain::account::{Account, AccountError, AccountKind, AccountName, AccountTree};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::{Commodity, Namespace};

use super::starting_balance::{Working, check_can_have_starting_balance};
use crate::history::{Change, EntityState, EntityType, Summary};
use crate::ports::{BookStore, StoreRead};
use crate::queries::accounts::{TargetPurpose, targets};
use crate::session::{
    AccountDraft, BookSession, Committed, CommodityChoice, Outcome, ParentChoice, StartingBalance,
};
use crate::{AppError, Origin, summary};
use kuducash_domain::transaction;

fn tree(r: &dyn StoreRead) -> Result<AccountTree, AppError> {
    Ok(AccountTree::new(r.accounts()?, r.accounts_with_splits()?))
}

fn commodity(r: &dyn StoreRead, id: CommodityId) -> Result<Commodity, AppError> {
    r.commodities()?
        .into_iter()
        .find(|c| c.id() == id)
        .ok_or(AppError::NotFound {
            entity: EntityType::Commodity,
        })
}

fn name_summary(key: &str, account: &Account) -> Summary {
    Summary::new(key).with("name", account.name.as_str())
}

impl<S: BookStore> BookSession<S> {
    /// The commodity for a new account, and the change that adds a currency the book
    /// doesn't have yet (DOM-MONEY rule 2).
    fn choose_commodity(
        &self,
        r: &dyn StoreRead,
        choice: CommodityChoice,
    ) -> Result<(Commodity, Option<Change>), AppError> {
        match choice {
            CommodityChoice::Existing(id) => Ok((commodity(r, id)?, None)),
            CommodityChoice::Currency(code) => {
                let candidate = Commodity::currency(CommodityId::from_uuid(self.new_id()?), &code)?;
                let existing = r.commodities()?.into_iter().find(|c| {
                    *c.namespace() == Namespace::Currency && c.symbol() == candidate.symbol()
                });
                Ok(match existing {
                    Some(c) => (c, None),
                    None => {
                        let change = Change::create(EntityState::Commodity(candidate.clone()));
                        (candidate, Some(change))
                    }
                })
            }
        }
    }

    /// Creates an account, adding its currency to the book if needed. This is the path
    /// of importers and tools, which may also create opening-balance accounts; what users
    /// enter goes through [`Self::create_account_starting`].
    pub fn create_account(
        &self,
        origin: Origin,
        draft: AccountDraft,
    ) -> Result<Committed<Account>, AppError> {
        self.create_account_with(origin, draft, None)
    }

    /// Creates an account with its starting balance, the opening-balance account if it
    /// is needed, and the currency if the book lacks it, as one command (FEAT-ACCOUNTS
    /// 4.2). A starting balance of zero creates no transaction (4.3).
    pub fn create_account_starting(
        &self,
        origin: Origin,
        draft: AccountDraft,
        starting: Option<StartingBalance>,
    ) -> Result<Committed<Account>, AppError> {
        // Opening-balance accounts are created only by KuduCash (FEAT-ACCOUNTS 1.2).
        if draft.kind == Some(AccountKind::OpeningBalance) {
            return Err(AppError::KindReserved);
        }
        self.create_account_with(origin, draft, starting)
    }

    fn create_account_with(
        &self,
        origin: Origin,
        draft: AccountDraft,
        starting: Option<StartingBalance>,
    ) -> Result<Committed<Account>, AppError> {
        self.command(origin, "create_account", |w| {
            let mut wk = Working::load(w)?;
            let (commodity, currency_change) = self.choose_commodity(w, draft.commodity)?;
            if let Some(change) = currency_change {
                wk.changes.push(change);
                wk.commodities.push(commodity.clone());
            }
            let mut account = Account::new(
                AccountId::from_uuid(self.new_id()?),
                draft.name,
                draft.class,
                draft.kind,
                &commodity,
                draft.parent,
            )?;
            account.placeholder = draft.placeholder;
            account.hidden = draft.hidden;
            account.code = draft.code;
            account.description = draft.description;
            account.notes = draft.notes;
            // An empty reference means none.
            account.statement_ref = draft.statement_ref.filter(|r| !r.is_empty());
            let account = wk.add_account(account)?;
            if let Some(s) = starting.filter(|s| !s.amount.is_zero()) {
                check_can_have_starting_balance(&account, &commodity)?;
                self.add_starting_balance(&mut wk, &account, s.amount, s.as_of, &s.labels)?;
            }
            Ok(Outcome {
                summary: name_summary(summary::CREATE_ACCOUNT, &account),
                value: account,
                changes: wk.changes,
            })
        })
    }

    /// Replaces an account's attributes (DOM-ACCOUNT rules 3, 5, 6, 8–11).
    pub fn update_account(
        &self,
        origin: Origin,
        account: Account,
    ) -> Result<Committed<Account>, AppError> {
        self.update_account_inner(origin, account, None)
    }

    /// An account edit from a form, which can't carry the CSV layout: the stored layout
    /// stays, unless `forget_csv_layout` removes it (FEAT-IMPORT-CSV 5.4), in the same
    /// undoable change.
    pub fn update_account_edit(
        &self,
        origin: Origin,
        account: Account,
        forget_csv_layout: bool,
    ) -> Result<Committed<Account>, AppError> {
        self.update_account_inner(origin, account, Some(forget_csv_layout))
    }

    /// `edit` is `Some(forget)` for a form edit, `None` when `account` carries the layout.
    fn update_account_inner(
        &self,
        origin: Origin,
        mut account: Account,
        edit: Option<bool>,
    ) -> Result<Committed<Account>, AppError> {
        // An empty statement account number means none.
        account.statement_ref = account.statement_ref.take().filter(|r| !r.is_empty());
        self.command(origin, "update_account", |w| {
            let tree = tree(w)?;
            let existing = tree
                .get(account.id)
                .cloned()
                .ok_or(AccountError::NotFound)?;
            if let Some(forget) = edit {
                account.csv_layout = if forget {
                    None
                } else {
                    existing.csv_layout.clone()
                };
            }
            // Opening-balance accounts are made and kept by KuduCash (FEAT-ACCOUNTS 1.2).
            if (existing.kind == AccountKind::OpeningBalance)
                != (account.kind == AccountKind::OpeningBalance)
            {
                return Err(AppError::KindReserved);
            }
            tree.validate_update(&account, &commodity(w, account.commodity)?)?;
            Ok(Outcome {
                summary: name_summary(summary::UPDATE_ACCOUNT, &account),
                changes: vec![Change::update(
                    EntityState::Account(existing),
                    EntityState::Account(account.clone()),
                )],
                value: account,
            })
        })
    }

    /// Changes one stored account through `change`, validated as an update, with the
    /// summary `key`.
    fn change_account(
        &self,
        origin: Origin,
        command: &str,
        id: AccountId,
        change: impl FnOnce(&mut Account),
        summary: impl FnOnce(&Account, &Account) -> Summary,
    ) -> Result<Committed<Account>, AppError> {
        self.command(origin, command, |w| {
            let tree = tree(w)?;
            let existing = tree.get(id).cloned().ok_or(AccountError::NotFound)?;
            let mut updated = existing.clone();
            change(&mut updated);
            tree.validate_update(&updated, &commodity(w, updated.commodity)?)?;
            Ok(Outcome {
                summary: summary(&existing, &updated),
                changes: vec![Change::update(
                    EntityState::Account(existing),
                    EntityState::Account(updated.clone()),
                )],
                value: updated,
            })
        })
    }

    /// Renames an account (FEAT-ACCOUNTS 2.5).
    pub fn rename_account(
        &self,
        origin: Origin,
        id: AccountId,
        name: AccountName,
    ) -> Result<Committed<Account>, AppError> {
        self.change_account(
            origin,
            "rename_account",
            id,
            |a| a.name = name,
            |old, new| {
                Summary::new(summary::RENAME_ACCOUNT)
                    .with("old", old.name.as_str())
                    .with("name", new.name.as_str())
            },
        )
    }

    /// Moves an account, with its sub-accounts, below `parent` or to the top level
    /// (FEAT-ACCOUNTS 5; DOM-ACCOUNT rules 5 and 8).
    pub fn move_account(
        &self,
        origin: Origin,
        id: AccountId,
        parent: Option<AccountId>,
    ) -> Result<Committed<Account>, AppError> {
        self.change_account(
            origin,
            "move_account",
            id,
            |a| a.parent = parent,
            |_, new| name_summary(summary::MOVE_ACCOUNT, new),
        )
    }

    /// Hides or unhides an account (FEAT-ACCOUNTS 6; DOM-ACCOUNT rule 12).
    pub fn set_account_hidden(
        &self,
        origin: Origin,
        id: AccountId,
        hidden: bool,
    ) -> Result<Committed<Account>, AppError> {
        let key = if hidden {
            summary::HIDE_ACCOUNT
        } else {
            summary::UNHIDE_ACCOUNT
        };
        self.change_account(
            origin,
            "set_account_hidden",
            id,
            |a| a.hidden = hidden,
            |_, new| name_summary(key, new),
        )
    }

    /// Deletes an account with no splits and no children (DOM-ACCOUNT rules 13 and 14).
    pub fn delete_account(&self, origin: Origin, id: AccountId) -> Result<Committed<()>, AppError> {
        self.command(origin, "delete_account", |w| {
            let tree = tree(w)?;
            tree.validate_delete(id)?;
            let existing = tree.get(id).cloned().ok_or(AccountError::NotFound)?;
            Ok(Outcome {
                summary: name_summary(summary::DELETE_ACCOUNT, &existing),
                changes: vec![Change::delete(EntityState::Account(existing))],
                value: (),
            })
        })
    }

    /// Deletes an account after moving its splits to `transactions_to` and its
    /// sub-accounts to `children_to`, as one command (FEAT-ACCOUNTS 7.2, 7.4). Split ids,
    /// values, amounts, memos and reconcile states are kept.
    pub fn delete_account_moving(
        &self,
        origin: Origin,
        id: AccountId,
        transactions_to: Option<AccountId>,
        children_to: Option<ParentChoice>,
    ) -> Result<Committed<()>, AppError> {
        self.command(origin, "delete_account_moving", |w| {
            let mut accounts = w.accounts()?;
            let me = accounts
                .iter()
                .find(|a| a.id == id)
                .cloned()
                .ok_or(AccountError::NotFound)?;
            let txn_ids = w.transactions_with_splits_in(&[id])?;
            let children: Vec<AccountId> = accounts
                .iter()
                .filter(|a| a.parent == Some(id))
                .map(|a| a.id)
                .collect();
            if me.kind == AccountKind::OpeningBalance && !txn_ids.is_empty() {
                return Err(AppError::OpeningBalanceInUse);
            }
            let mut changes = Vec::new();
            let mut target_name = None;
            if !txn_ids.is_empty() {
                let to = transactions_to.ok_or(AppError::DeleteNeedsTarget)?;
                if !targets(&accounts, id, TargetPurpose::Transactions)?.contains(&to) {
                    return Err(AppError::InvalidTarget);
                }
                target_name = accounts
                    .iter()
                    .find(|a| a.id == to)
                    .map(|a| a.name.as_str().to_owned());
                for old in w.transactions(&txn_ids)? {
                    let mut new = old.clone();
                    for s in new.splits.iter_mut().filter(|s| s.account == id) {
                        s.account = to;
                    }
                    let (txn_changes, ctx) = self.replace(w, old, &new)?;
                    transaction::validate(&new, &ctx).map_err(AppError::Transaction)?;
                    changes.extend(txn_changes);
                }
            }
            if !children.is_empty() {
                let choice = children_to.ok_or(AppError::DeleteNeedsTarget)?;
                let parent = match choice {
                    ParentChoice::TopLevel => None,
                    ParentChoice::Account(p) => {
                        if !targets(&accounts, id, TargetPurpose::Children)?.contains(&p) {
                            return Err(AppError::InvalidTarget);
                        }
                        Some(p)
                    }
                };
                let with_splits = w.accounts_with_splits()?;
                for child in children {
                    let tree = AccountTree::new(accounts.clone(), with_splits.clone());
                    let existing = tree.get(child).cloned().ok_or(AccountError::NotFound)?;
                    let mut moved = existing.clone();
                    moved.parent = parent;
                    match tree.validate_update(&moved, &commodity(w, moved.commodity)?) {
                        Ok(()) => {}
                        Err(AccountError::DuplicateName) => {
                            return Err(AppError::ChildNameTaken { child });
                        }
                        Err(e) => return Err(e.into()),
                    }
                    for a in accounts.iter_mut().filter(|a| a.id == child) {
                        a.parent = parent;
                    }
                    changes.push(Change::update(
                        EntityState::Account(existing),
                        EntityState::Account(moved),
                    ));
                }
            }
            changes.push(Change::delete(EntityState::Account(me.clone())));
            let summary = match target_name {
                Some(target) => name_summary(summary::MERGE_ACCOUNT, &me).with("target", target),
                None => name_summary(summary::DELETE_ACCOUNT, &me),
            };
            Ok(Outcome {
                summary,
                changes,
                value: (),
            })
        })
    }
}
