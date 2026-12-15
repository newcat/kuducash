//! What validation needs from the book, loaded through the ports.

use std::collections::HashMap;

use kuducash_domain::account::Account;
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::Commodity;
use kuducash_domain::transaction::TransactionContext;

use crate::AppError;
use crate::ports::StoreRead;

/// All commodities, plus only the accounts a command touches, so that saving stays fast
/// in a large book (NFR-PERFORMANCE P2).
pub(crate) struct StoreContext {
    pub commodities: HashMap<CommodityId, Commodity>,
    pub accounts: HashMap<AccountId, Account>,
}

impl StoreContext {
    pub fn load(r: &dyn StoreRead, accounts: &[AccountId]) -> Result<StoreContext, AppError> {
        Ok(StoreContext {
            commodities: r.commodities()?.into_iter().map(|c| (c.id(), c)).collect(),
            accounts: r
                .accounts_by_id(accounts)?
                .into_iter()
                .map(|a| (a.id, a))
                .collect(),
        })
    }
}

impl TransactionContext for StoreContext {
    fn commodity(&self, id: CommodityId) -> Option<&Commodity> {
        self.commodities.get(&id)
    }

    fn account(&self, id: AccountId) -> Option<&Account> {
        self.accounts.get(&id)
    }
}
