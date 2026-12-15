//! The setup flow's commands (FEAT-BOOK-CREATE 2 steps 3 and 4): accounts with their
//! starting balances (FEAT-ACCOUNTS 4) and starter categories (FEAT-BOOK-CREATE 3), each
//! as one command with one history entry.

use std::collections::HashMap;

use jiff::civil::Date;
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::{Commodity, Namespace};

use super::starting_balance::Working;
use crate::history::{Change, EntityState, Summary};
use crate::ports::BookStore;
use crate::session::{BookSession, Committed, Outcome, SetUpAccountRow, StartingBalanceLabels};
use crate::templates::{TemplateKey, template};
use crate::{AppError, Origin, summary};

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
        if let Some(balance) = row.starting_balance {
            self.add_starting_balance(wk, &account, balance, as_of, labels)?;
        }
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
