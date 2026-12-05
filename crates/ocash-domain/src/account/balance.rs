//! Account balances and the plain-mode display sign (DOM-ACCOUNT 15–17).

use std::collections::{BTreeMap, HashMap};

use jiff::civil::Date;
use rust_decimal::Decimal;

use super::{AccountClass, AccountTree};
use crate::ids::{AccountId, CommodityId};
use crate::money::{MoneyError, exact_add};

/// The sum of the split amounts dated on or before `as_of` (rule 15).
pub fn own_balance(
    splits: impl IntoIterator<Item = (Date, Decimal)>,
    as_of: Date,
) -> Result<Decimal, MoneyError> {
    splits
        .into_iter()
        .filter(|(date, _)| *date <= as_of)
        .try_fold(Decimal::ZERO, |total, (_, amount)| exact_add(total, amount))
}

/// The own balances of `id` and all its descendants, summed per commodity (rule 16).
/// Accounts missing from `own` count as zero; there is no conversion between commodities.
pub fn total_balance(
    tree: &AccountTree,
    id: AccountId,
    own: &HashMap<AccountId, Decimal>,
) -> Result<BTreeMap<CommodityId, Decimal>, MoneyError> {
    let mut totals: BTreeMap<CommodityId, Decimal> = BTreeMap::new();
    for account_id in std::iter::once(id).chain(tree.descendants(id)) {
        let Some(account) = tree.get(account_id) else {
            continue;
        };
        let amount = own.get(&account_id).copied().unwrap_or(Decimal::ZERO);
        let total = totals.entry(account.commodity).or_insert(Decimal::ZERO);
        *total = exact_add(*total, amount)?;
    }
    Ok(totals)
}

/// The balance as shown in plain mode: Income and Equity are negated so their normal
/// (credit) balances read as positive; all other classes keep the stored sign (rule 17).
#[must_use]
pub fn plain_display(class: AccountClass, raw: Decimal) -> Decimal {
    match class {
        AccountClass::Income | AccountClass::Equity => exact_neg(raw),
        _ => raw,
    }
}

fn exact_neg(value: Decimal) -> Decimal {
    let mut negated = -value;
    if negated.is_zero() {
        negated.set_sign_positive(true);
    }
    negated
}
