//! Accounts (FEAT-IMPORT-GNUCASH 5): class and kind from the GnuCash type, the tree
//! without GnuCash's root and template accounts, and the adjustments of rules 3–7.

use std::collections::{HashMap, HashSet};

use kuducash_app::import::{
    AdjustmentKind, ImportEnv, ImportError, ItemRef, ProblemKind, TextField,
};
use kuducash_domain::account::{Account, AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::AccountId;
use kuducash_domain::text::normalized_key;

use super::commodity::{CommodityMap, Resolved};
use super::text::{clean_name, shorten, with_suffix};
use super::{Collect, Scope, new_id};
use crate::raw::{GncAccount, GncBook};

pub(crate) struct AccountMap {
    /// Parents first, in tree order (depth first, siblings by name).
    pub accounts: Vec<Account>,
    /// GnuCash GUID → the imported account and its commodity's index.
    pub by_guid: HashMap<String, (AccountId, usize)>,
}

/// Class and kind of a GnuCash account type (5.2). The legacy types GnuCash still
/// knows but no longer creates map to their modern equivalents.
fn class_and_kind(gnc_type: &str, opening_balance: bool) -> Option<(AccountClass, AccountKind)> {
    use AccountClass::*;
    use AccountKind as K;
    Some(match gnc_type {
        "BANK" | "CHECKING" | "SAVINGS" | "MONEYMRKT" => (Asset, K::Bank),
        "CASH" => (Asset, K::Cash),
        "ASSET" | "CURRENCY" => (Asset, K::Other),
        "STOCK" | "MUTUAL" => (Asset, K::Investment),
        "RECEIVABLE" => (Asset, K::Receivable),
        "CREDIT" | "CREDITLINE" => (Liability, K::CreditCard),
        "LIABILITY" => (Liability, K::Other),
        "PAYABLE" => (Liability, K::Payable),
        "EQUITY" if opening_balance => (Equity, K::OpeningBalance),
        "EQUITY" | "TRADING" => (Equity, K::Other),
        "INCOME" => (Income, K::Category),
        "EXPENSE" => (Expense, K::Category),
        _ => return None,
    })
}

fn needs_currency(kind: AccountKind) -> bool {
    !matches!(kind, AccountKind::Investment | AccountKind::Other)
}

/// One imported account while the tree is being built.
struct Draft<'a> {
    gnc: &'a GncAccount,
    path: Vec<String>,
    class: AccountClass,
    kind: AccountKind,
    commodity: usize,
    name: String,
    notes: Vec<String>,
    parent: Option<&'a str>,
}

pub(crate) fn map(
    book: &GncBook,
    scope: &Scope<'_>,
    commodities: &CommodityMap,
    env: &ImportEnv<'_>,
    collect: &mut Collect,
) -> Result<AccountMap, ImportError> {
    let mut splits: HashMap<&str, u64> = HashMap::new();
    for t in &book.transactions {
        for s in &t.splits {
            *splits.entry(s.account.as_str()).or_default() += 1;
        }
    }

    // Rules 2, 3 and 6 per account; accounts with a problem are left out of the tree.
    let mut drafts: HashMap<&str, Draft<'_>> = HashMap::new();
    for gnc in &book.accounts {
        if !scope.imported.contains(gnc.guid.as_str()) {
            continue;
        }
        let path = scope.path(&gnc.guid);
        let item = ItemRef::Account { path: path.clone() };
        let guid = gnc.guid.as_str();
        let dangling = gnc
            .parent
            .as_deref()
            .is_some_and(|p| !scope.by_guid.contains_key(p));
        let Some((class, mut kind)) = class_and_kind(&gnc.kind, gnc.slots.opening_balance) else {
            collect.problem(ProblemKind::MissingReference, item, None, None, guid);
            continue;
        };
        if dangling {
            collect.problem(ProblemKind::MissingReference, item, None, None, guid);
            continue;
        }
        let commodity = match gnc.commodity.as_ref().map(|c| commodities.resolve(c)) {
            Some(Resolved::Ok(i)) => i,
            // The unsupported currency is reported once for the whole book.
            Some(Resolved::Unsupported) => continue,
            Some(Resolved::Missing) | None => {
                collect.problem(ProblemKind::MissingReference, item, None, None, guid);
                continue;
            }
        };
        if gnc.kind == "TRADING" {
            collect.adjust(
                AdjustmentKind::TradingAccount,
                item.clone(),
                None,
                None,
                guid,
            );
        }
        if !commodities.get(commodity).is_currency() {
            if matches!(class, AccountClass::Income | AccountClass::Expense) {
                collect.problem(ProblemKind::IncomeExpenseInSecurity, item, None, None, guid);
                continue;
            }
            if needs_currency(kind) {
                collect.adjust(
                    AdjustmentKind::KindToOther,
                    item.clone(),
                    Some(gnc.kind.clone()),
                    None,
                    guid,
                );
                kind = AccountKind::Other;
            }
        }
        let mut notes: Vec<String> = Vec::new();
        let (cleaned, changed) = clean_name(&gnc.name);
        let mut name = cleaned;
        if name.is_empty() {
            name.clone_from(&env.texts.unnamed_account);
            collect.adjust(
                AdjustmentKind::NameEmpty,
                item.clone(),
                None,
                Some(name.clone()),
                guid,
            );
        } else if changed {
            collect.adjust(
                AdjustmentKind::NameCleaned,
                item.clone(),
                Some(gnc.name.clone()),
                Some(name.clone()),
                guid,
            );
        }
        if let Some(short) = shorten(&name, 200) {
            notes.push(env.texts.note_line(TextField::AccountName, None, &name));
            collect.adjust(
                AdjustmentKind::TextShortened(TextField::AccountName),
                item.clone(),
                Some(name.clone()),
                Some(short.trim_end().to_owned()),
                guid,
            );
            name = short.trim_end().to_owned();
        }
        drafts.insert(
            guid,
            Draft {
                gnc,
                path,
                class,
                kind,
                commodity,
                name,
                notes,
                parent: gnc.parent.as_deref(),
            },
        );
    }

    // Rule 5: a subtree whose class differs from its parent's moves to the top level.
    let guids: Vec<&str> = drafts.keys().copied().collect();
    for guid in guids {
        let parent = drafts[guid].parent;
        let parent_class = parent.and_then(|p| drafts.get(p)).map(|p| p.class);
        let draft = drafts.get_mut(guid).expect("draft exists");
        match parent_class {
            Some(c) if c == draft.class => {}
            Some(from) => {
                draft.parent = None;
                // The classes it moved between name the place in the UI's text.
                collect.adjust(
                    AdjustmentKind::MovedToTop,
                    ItemRef::Account {
                        path: draft.path.clone(),
                    },
                    Some(class_code(from).to_owned()),
                    Some(class_code(draft.class).to_owned()),
                    guid,
                );
            }
            // GnuCash's root, or an account left out because of a problem.
            None => draft.parent = None,
        }
    }

    // The tree order: depth first, siblings by name (NFC, case-insensitive, then raw).
    let mut children: HashMap<Option<&str>, Vec<&str>> = HashMap::new();
    for (guid, d) in &drafts {
        children.entry(d.parent).or_default().push(guid);
    }
    for list in children.values_mut() {
        list.sort_by(|a, b| {
            let (da, db) = (&drafts[a], &drafts[b]);
            (normalized_key(&da.name), &da.name, a).cmp(&(normalized_key(&db.name), &db.name, b))
        });
    }
    let mut order: Vec<&str> = Vec::new();
    let mut stack: Vec<&str> = children.get(&None).cloned().unwrap_or_default();
    stack.reverse();
    let mut visited: HashSet<&str> = HashSet::new();
    while let Some(g) = stack.pop() {
        if !visited.insert(g) {
            continue;
        }
        order.push(g);
        if let Some(kids) = children.get(&Some(g)) {
            stack.extend(kids.iter().rev());
        }
    }

    let mut ids: HashMap<&str, AccountId> = HashMap::new();
    for g in &order {
        ids.insert(g, AccountId::from_uuid(new_id(env)?));
    }

    // Rules 4 and 6 (duplicates), in tree order, then the domain constructor.
    let mut sibling_keys: HashMap<Option<&str>, HashSet<String>> = HashMap::new();
    let mut opening: HashSet<usize> = HashSet::new();
    let mut out = AccountMap {
        accounts: Vec::new(),
        by_guid: HashMap::new(),
    };
    for g in order {
        let d = drafts.get_mut(g).expect("draft exists");
        let item = ItemRef::Account {
            path: d.path.clone(),
        };
        let taken = sibling_keys.entry(d.parent).or_default();
        let base = d.name.clone();
        let mut n = 2;
        while taken.contains(&normalized_key(&d.name)) {
            d.name = with_suffix(&base, &format!(" ({n})"), 200);
            n += 1;
        }
        if d.name != base {
            collect.adjust(
                AdjustmentKind::NameDeduplicated,
                item.clone(),
                Some(base),
                Some(d.name.clone()),
                g,
            );
        }
        taken.insert(normalized_key(&d.name));
        if d.kind == AccountKind::OpeningBalance && !opening.insert(d.commodity) {
            d.kind = AccountKind::Other;
            collect.adjust(
                AdjustmentKind::SecondOpeningBalance,
                item.clone(),
                None,
                None,
                g,
            );
        }

        let commodity = commodities.get(d.commodity);
        let built = AccountName::parse(&d.name).and_then(|name| {
            Account::new(
                ids[g],
                name,
                d.class,
                Some(d.kind),
                commodity,
                d.parent.map(|p| ids[p]),
            )
        });
        let Ok(mut account) = built else {
            collect.problem(ProblemKind::MissingReference, item, None, None, g);
            continue;
        };
        let gnc = d.gnc;
        if gnc.slots.placeholder {
            if splits.get(g).copied().unwrap_or(0) > 0 {
                collect.adjust(
                    AdjustmentKind::PlaceholderWithSplits,
                    item.clone(),
                    None,
                    None,
                    g,
                );
            } else {
                account.placeholder = true;
            }
        }
        account.hidden = gnc.slots.hidden;
        account.code = text_field(
            &gnc.code,
            32,
            TextField::AccountCode,
            &item,
            g,
            env,
            collect,
            &mut d.notes,
        );
        account.description = text_field(
            &gnc.description,
            500,
            TextField::AccountDescription,
            &item,
            g,
            env,
            collect,
            &mut d.notes,
        );
        let mut notes: Vec<String> = gnc
            .slots
            .notes
            .iter()
            .filter(|n| !n.is_empty())
            .cloned()
            .collect();
        notes.append(&mut d.notes);
        account.notes = (!notes.is_empty()).then(|| notes.join("\n"));
        if account.validate_fields(commodity).is_err() {
            collect.problem(ProblemKind::MissingReference, item, None, None, g);
            continue;
        }
        out.by_guid.insert(g.to_owned(), (account.id, d.commodity));
        out.accounts.push(account);
    }
    Ok(out)
}

/// An optional text field, shortened to `max` with the full text kept in the notes.
#[allow(clippy::too_many_arguments)]
fn text_field(
    text: &str,
    max: usize,
    field: TextField,
    item: &ItemRef,
    guid: &str,
    env: &ImportEnv<'_>,
    collect: &mut Collect,
    notes: &mut Vec<String>,
) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    match shorten(text, max) {
        None => Some(text.to_owned()),
        Some(short) => {
            notes.push(env.texts.note_line(field, None, text));
            collect.adjust(
                AdjustmentKind::TextShortened(field),
                item.clone(),
                Some(text.to_owned()),
                Some(short.clone()),
                guid,
            );
            Some(short)
        }
    }
}

/// The class's code, as the contract spells it.
fn class_code(class: AccountClass) -> &'static str {
    match class {
        AccountClass::Asset => "asset",
        AccountClass::Liability => "liability",
        AccountClass::Equity => "equity",
        AccountClass::Income => "income",
        AccountClass::Expense => "expense",
    }
}
