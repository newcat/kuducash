//! The "Everyday" template (FEAT-BOOK-CREATE 3.3).

use super::{TemplateNode, income, spending};

const H: Option<&str> = Some("housing");
const F: Option<&str> = Some("food");
const T: Option<&str> = Some("transport");
const S: Option<&str> = Some("shopping");
const L: Option<&str> = Some("leisure");

pub(super) const NODES: &[TemplateNode] = &[
    income("salary"),
    income("interest_dividends"),
    income("gifts_received"),
    income("refunds"),
    income("other_income"),
    spending("housing", None),
    spending("rent_mortgage", H),
    spending("utilities", H),
    spending("household_supplies", H),
    spending("food", None),
    spending("groceries", F),
    spending("eating_out", F),
    spending("transport", None),
    spending("public_transport", T),
    spending("car_fuel", T),
    spending("health", None),
    spending("insurance", None),
    spending("phone_internet", None),
    spending("shopping", None),
    spending("clothing", S),
    spending("electronics", S),
    spending("leisure", None),
    spending("hobbies", L),
    spending("holidays", L),
    spending("subscriptions", L),
    spending("gifts_donations", None),
    spending("education", None),
    spending("fees_charges", None),
    spending("taxes", None),
    spending("other_spending", None),
];
