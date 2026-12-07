//! The setup flow's commands (FEAT-BOOK-CREATE 2 steps 3 and 4): accounts with their
//! starting balances (FEAT-ACCOUNTS 4) and starter categories (FEAT-BOOK-CREATE 3), each
//! as one command with one history entry.

use std::collections::HashMap;

use jiff::civil::Date;
use ocash_domain::account::{Account, AccountClass, AccountKind, AccountName, AccountTree};
use ocash_domain::ids::{AccountId, CommodityId, TransactionId};
use ocash_domain::money::{Commodity, Namespace};
use ocash_domain::transaction::{self, ReconcileState};
use rust_decimal::Decimal;

use crate::context::StoreContext;
use crate::history::{Change, EntityState, Summary};
use crate::ports::{BookStore, StoreRead};
use crate::session::{
    BookSession, Committed, Outcome, SetUpAccountRow, SplitDraft, StartingBalanceLabels,
    TransactionDraft,
};
use crate::templates::{TemplateKey, template};
use crate::{AppError, Origin, summary};

/// What the setup commands add up as they go: rows later in one command see the
/// accounts and currencies created by earlier ones.
struct Working {
    commodities: Vec<Commodity>,
    accounts: Vec<Account>,
    with_splits: Vec<AccountId>,
    default_currency: CommodityId,
    changes: Vec<Change>,
}

impl Working {
    fn load(r: &dyn StoreRead) -> Result<Working, AppError> {
        Ok(Working {
            commodities: r.commodities()?,
            accounts: r.accounts()?,
            with_splits: r.accounts_with_splits()?,
            default_currency: r.settings()?.default_currency,
            changes: Vec::new(),
        })
    }

    fn commodity(&self, id: CommodityId) -> Option<&Commodity> {
        self.commodities.iter().find(|c| c.id() == id)
    }

    /// Validates `account` against the tree so far and records its creation.
    fn add_account(&mut self, account: Account) -> Result<Account, AppError> {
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

impl<S: BookStore> BookSession<S> {
    /// The book's currency with ISO code `code`, adding it when the book doesn't have it
    /// yet (DOM-MONEY rule 2).
    fn setup_currency(&self, wk: &mut Working, code: &str) -> Result<Commodity, AppError> {
        let candidate = Commodity::currency(CommodityId::from_uuid(self.new_id()?), code)?;
        if let Some(existing) = wk
            .commodities
            .iter()
            .find(|c| *c.namespace() == Namespace::Currency && c.symbol() == candidate.symbol())
        {
            return Ok(existing.clone());
        }
        wk.changes
            .push(Change::create(EntityState::Commodity(candidate.clone())));
        wk.commodities.push(candidate.clone());
        Ok(candidate)
    }

    /// The opening-balance account for `commodity`, created on first use and named in
    /// the UI language, with the ISO code appended for currencies other than the book's
    /// default (FEAT-ACCOUNTS 4.2).
    fn opening_balance_account(
        &self,
        wk: &mut Working,
        commodity: &Commodity,
        labels: &StartingBalanceLabels,
    ) -> Result<AccountId, AppError> {
        if let Some(a) = wk.accounts.iter().find(|a| {
            a.class == AccountClass::Equity
                && a.kind == AccountKind::OpeningBalance
                && a.commodity == commodity.id()
        }) {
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

    fn set_up_row(
        &self,
        wk: &mut Working,
        row: SetUpAccountRow,
        as_of: Date,
        labels: &StartingBalanceLabels,
    ) -> Result<Account, AppError> {
        if !matches!(row.class, AccountClass::Asset | AccountClass::Liability) {
            return Err(AppError::NotAnAccountType);
        }
        let commodity = self.setup_currency(wk, &row.currency)?;
        let account = wk.add_account(Account::new(
            AccountId::from_uuid(self.new_id()?),
            row.name,
            row.class,
            Some(row.kind),
            &commodity,
            None,
        )?)?;
        let Some(balance) = row.starting_balance.filter(|b| !b.is_zero()) else {
            return Ok(account);
        };
        let opening = self.opening_balance_account(wk, &commodity, labels)?;
        let split = |account: AccountId, amount: Decimal| SplitDraft {
            id: None,
            account,
            value: amount,
            amount,
            memo: String::new(),
            action: None,
            reconcile: ReconcileState::NotReconciled,
        };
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
        wk.changes
            .push(Change::create(EntityState::Transaction(txn)));
        wk.with_splits.extend([account.id, opening]);
        Ok(account)
    }

    /// Creates the setup flow's accounts in order, each with its starting balance as of
    /// `as_of`, as one command. A failing row stores nothing and is reported as
    /// `AppError::Batch` with its index.
    pub fn set_up_accounts(
        &self,
        origin: Origin,
        rows: Vec<SetUpAccountRow>,
        as_of: Date,
        labels: StartingBalanceLabels,
    ) -> Result<Committed<Vec<Account>>, AppError> {
        self.command(origin, "set_up_accounts", |w| {
            let mut wk = Working::load(w)?;
            let mut created = Vec::with_capacity(rows.len());
            for (index, row) in rows.into_iter().enumerate() {
                let account =
                    self.set_up_row(&mut wk, row, as_of, &labels)
                        .map_err(|e| AppError::Batch {
                            index,
                            error: Box::new(e),
                        })?;
                created.push(account);
            }
            Ok(Outcome {
                summary: Summary::new(summary::SET_UP_ACCOUNTS)
                    .with("count", created.len().to_string()),
                value: created,
                changes: wk.changes,
            })
        })
    }

    /// Creates the chosen categories of `template` with the names given (in the UI
    /// language), as one command. Every slug must be in the template, and every chosen
    /// category's parent must be chosen too.
    pub fn set_up_categories(
        &self,
        origin: Origin,
        key: TemplateKey,
        categories: Vec<(String, AccountName)>,
    ) -> Result<Committed<Vec<Account>>, AppError> {
        let nodes = template(key);
        let mut names: HashMap<String, AccountName> = HashMap::new();
        for (slug, name) in categories {
            if !nodes.iter().any(|n| n.slug == slug) {
                return Err(AppError::UnknownCategory);
            }
            names.insert(slug, name);
        }
        for n in nodes.iter().filter(|n| names.contains_key(n.slug)) {
            if n.parent.is_some_and(|p| !names.contains_key(p)) {
                return Err(AppError::ParentMissing);
            }
        }
        self.command(origin, "set_up_categories", |w| {
            let mut wk = Working::load(w)?;
            let currency = wk
                .commodity(wk.default_currency)
                .cloned()
                .ok_or(AppError::Store {
                    code: "storage.not_found",
                })?;
            let mut ids: HashMap<&str, AccountId> = HashMap::new();
            let mut created = Vec::new();
            for n in nodes {
                let Some(name) = names.remove(n.slug) else {
                    continue;
                };
                let parent = n.parent.and_then(|p| ids.get(p).copied());
                let account = wk.add_account(Account::new(
                    AccountId::from_uuid(self.new_id()?),
                    name,
                    n.class,
                    Some(AccountKind::Category),
                    &currency,
                    parent,
                )?)?;
                ids.insert(n.slug, account.id);
                created.push(account);
            }
            Ok(Outcome {
                summary: Summary::new(summary::SET_UP_CATEGORIES)
                    .with("count", created.len().to_string()),
                value: created,
                changes: wk.changes,
            })
        })
    }
}
