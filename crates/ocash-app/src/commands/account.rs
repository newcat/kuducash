//! Account commands (DOM-ACCOUNT).

use ocash_domain::account::{Account, AccountError, AccountKind, AccountName, AccountTree};
use ocash_domain::ids::{AccountId, CommodityId};
use ocash_domain::money::{Commodity, Namespace};

use super::starting_balance::{Working, check_can_have_starting_balance};
use crate::history::{Change, EntityState, EntityType, Summary};
use crate::ports::{BookStore, StoreRead};
use crate::session::{
    AccountDraft, BookSession, Committed, CommodityChoice, Outcome, StartingBalance,
};
use crate::{AppError, Origin, summary};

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
        // Opening-balance accounts are created only by ocash (FEAT-ACCOUNTS 1.2).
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
        self.command(origin, "update_account", |w| {
            let tree = tree(w)?;
            let existing = tree
                .get(account.id)
                .cloned()
                .ok_or(AccountError::NotFound)?;
            // Opening-balance accounts are made and kept by ocash (FEAT-ACCOUNTS 1.2).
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
}
