//! The "Minimal" template (FEAT-BOOK-CREATE 3.4).

use super::{TemplateNode, income, spending};

pub(super) const NODES: &[TemplateNode] = &[
    income("salary"),
    income("other_income"),
    spending("housing", None),
    spending("groceries", None),
    spending("transport", None),
    spending("other_spending", None),
];
