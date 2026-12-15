//! GnuCash KVP slots, flattened to full '/'-separated paths, and what the import reads
//! from them. Both readers produce the same flat list, so slots mean the same in both
//! formats.

use crate::raw::{GncAccountSlots, Rational};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotValue {
    Str(String),
    Numeric(Rational),
    Frame,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub path: String,
    pub value: SlotValue,
}

fn string<'a>(slots: &'a [Slot], path: &str) -> Option<&'a str> {
    slots.iter().find_map(|s| match &s.value {
        SlotValue::Str(v) if s.path == path => Some(v.as_str()),
        _ => None,
    })
}

fn numeric(slots: &[Slot], path: &str) -> Option<Rational> {
    slots.iter().find_map(|s| match s.value {
        SlotValue::Numeric(v) if s.path == path => Some(v),
        _ => None,
    })
}

fn has(slots: &[Slot], path: &str) -> bool {
    slots
        .iter()
        .any(|s| s.path == path || s.path.starts_with(&format!("{path}/")))
}

/// The account options of FEAT-IMPORT-GNUCASH 10 (plan decision 5).
const ACCOUNT_OPTIONS: &[&str] = &[
    "color",
    "tax-related",
    "tax-US",
    "reconcile-info",
    "last-num",
    "sort-order",
    "sort-reversed",
];

/// What an account's slots say. `hidden` and `placeholder` are ORed in by the caller
/// where the format stores them as columns.
#[must_use]
pub fn account_slots(slots: &[Slot]) -> GncAccountSlots {
    let truthy = |path| string(slots, path).is_some_and(|v| v == "true");
    GncAccountSlots {
        notes: string(slots, "notes").map(str::to_owned),
        hidden: truthy("hidden"),
        placeholder: truthy("placeholder"),
        opening_balance: string(slots, "equity-type") == Some("opening-balance"),
        has_options: ACCOUNT_OPTIONS.iter().any(|k| has(slots, k)),
        has_link: has(slots, "assoc_uri"),
        has_online: slots.iter().any(|s| s.path.starts_with("import-map")),
    }
}

/// A transaction's notes, void reason, link flag and online id.
pub struct TransactionSlots {
    pub notes: Option<String>,
    pub void_reason: Option<String>,
    pub has_link: bool,
    pub online_id: Option<String>,
}

#[must_use]
pub fn transaction_slots(slots: &[Slot]) -> TransactionSlots {
    TransactionSlots {
        notes: string(slots, "notes").map(str::to_owned),
        void_reason: string(slots, "void-reason").map(str::to_owned),
        has_link: has(slots, "assoc_uri"),
        online_id: string(slots, "online_id").map(str::to_owned),
    }
}

/// A split's void originals and online id.
pub struct SplitSlots {
    pub void_former_value: Option<Rational>,
    pub void_former_amount: Option<Rational>,
    pub online_id: Option<String>,
}

#[must_use]
pub fn split_slots(slots: &[Slot]) -> SplitSlots {
    SplitSlots {
        void_former_value: numeric(slots, "void-former-value"),
        void_former_amount: numeric(slots, "void-former-amount"),
        online_id: string(slots, "online_id").map(str::to_owned),
    }
}

/// The book's flags: (split action as number, has book options, has saved reports).
#[must_use]
pub fn book_flags(slots: &[Slot]) -> (bool, bool, bool) {
    let split_action = string(slots, "options/Accounts/Use Split Action Field for Number")
        .is_some_and(|v| v == "t" || v == "true");
    (
        split_action,
        has(slots, "options"),
        has(slots, "saved-reports"),
    )
}
