//! The account tree and the rules that need more than one account (DOM-ACCOUNT 4–13).

use std::collections::{BTreeMap, HashSet};

use super::{Account, AccountError, AccountKind, AccountName};
use crate::ids::AccountId;
use crate::money::Commodity;

/// A read model of all accounts of a book, plus which accounts have splits. The
/// application layer fills it from storage; the domain only reads it.
#[derive(Debug, Clone, Default)]
pub struct AccountTree {
    accounts: BTreeMap<AccountId, Account>,
    with_splits: HashSet<AccountId>,
}

impl AccountTree {
    pub fn new(
        accounts: impl IntoIterator<Item = Account>,
        with_splits: impl IntoIterator<Item = AccountId>,
    ) -> AccountTree {
        AccountTree {
            accounts: accounts.into_iter().map(|a| (a.id, a)).collect(),
            with_splits: with_splits.into_iter().collect(),
        }
    }

    #[must_use]
    pub fn get(&self, id: AccountId) -> Option<&Account> {
        self.accounts.get(&id)
    }

    /// The direct children of `parent` (`None`: the top-level accounts), ordered by
    /// name key, then id.
    #[must_use]
    pub fn children(&self, parent: Option<AccountId>) -> Vec<&Account> {
        let mut children: Vec<&Account> = self
            .accounts
            .values()
            .filter(|a| a.parent == parent)
            .collect();
        children.sort_by_cached_key(|a| (a.name.key(), a.id));
        children
    }

    /// All accounts below `id`, at any depth.
    #[must_use]
    pub fn descendants(&self, id: AccountId) -> Vec<AccountId> {
        let mut found = Vec::new();
        let mut pending = vec![id];
        while let Some(current) = pending.pop() {
            for child in self.accounts.values().filter(|a| a.parent == Some(current)) {
                if child.id != id && !found.contains(&child.id) {
                    found.push(child.id);
                    pending.push(child.id);
                }
            }
        }
        found
    }

    /// The path of names from the top level down to `id`.
    #[must_use]
    pub fn full_name(&self, id: AccountId) -> Option<Vec<&AccountName>> {
        let mut path = Vec::new();
        let mut current = self.get(id)?;
        loop {
            path.push(&current.name);
            match current.parent {
                // A stored tree never has cycles; the length bound only guards the loop.
                Some(parent) if path.len() <= self.accounts.len() => {
                    current = self.get(parent)?;
                }
                Some(_) => return None,
                None => break,
            }
        }
        path.reverse();
        Some(path)
    }

    fn has_splits(&self, id: AccountId) -> bool {
        self.with_splits.contains(&id)
    }

    fn has_children(&self, id: AccountId) -> bool {
        self.accounts.values().any(|a| a.parent == Some(id))
    }

    /// Rules 5, 6 and 10 for `account` at its (new) position. The account itself, if
    /// already stored, is excluded from the comparisons.
    fn validate_position(&self, account: &Account) -> Result<(), AccountError> {
        if let Some(parent_id) = account.parent {
            let parent = self.get(parent_id).ok_or(AccountError::ParentNotFound)?;
            if parent.class != account.class {
                return Err(AccountError::ClassMismatch);
            }
        }
        let key = account.name.key();
        let duplicate = self
            .accounts
            .values()
            .any(|a| a.id != account.id && a.parent == account.parent && a.name.key() == key);
        if duplicate {
            return Err(AccountError::DuplicateName);
        }
        if account.kind == AccountKind::OpeningBalance {
            let second = self.accounts.values().any(|a| {
                a.id != account.id
                    && a.kind == AccountKind::OpeningBalance
                    && a.commodity == account.commodity
            });
            if second {
                return Err(AccountError::DuplicateOpeningBalance);
            }
        }
        Ok(())
    }

    /// Whether `account` may be created. `commodity` is its commodity.
    pub fn validate_create(
        &self,
        account: &Account,
        commodity: &Commodity,
    ) -> Result<(), AccountError> {
        account.validate_fields(commodity)?;
        self.validate_position(account)
    }

    /// Whether the stored account may be replaced by `updated` (rules 3, 5, 6, 8–11).
    pub fn validate_update(
        &self,
        updated: &Account,
        commodity: &Commodity,
    ) -> Result<(), AccountError> {
        let existing = self.get(updated.id).ok_or(AccountError::NotFound)?;
        updated.validate_fields(commodity)?;
        if let Some(parent) = updated.parent
            && (parent == updated.id || self.descendants(updated.id).contains(&parent))
        {
            return Err(AccountError::Cycle);
        }
        if updated.class != existing.class && self.has_children(updated.id) {
            return Err(AccountError::ClassChangeWithChildren);
        }
        self.validate_position(updated)?;
        let has_splits = self.has_splits(updated.id);
        if updated.commodity != existing.commodity && has_splits {
            return Err(AccountError::CommodityChangeWithSplits);
        }
        if updated.placeholder && has_splits {
            return Err(AccountError::PlaceholderWithSplits);
        }
        Ok(())
    }

    /// Whether the account may be deleted: no splits and no children (rule 13).
    pub fn validate_delete(&self, id: AccountId) -> Result<(), AccountError> {
        self.get(id).ok_or(AccountError::NotFound)?;
        if self.has_splits(id) {
            return Err(AccountError::DeleteWithSplits);
        }
        if self.has_children(id) {
            return Err(AccountError::DeleteWithChildren);
        }
        Ok(())
    }
}
