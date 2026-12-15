//! Starter category templates (FEAT-BOOK-CREATE 3). Templates are data: stable slugs
//! and a structure. Names come from the UI's message catalog (`template.category.<slug>`)
//! at creation time and are stored as ordinary account names.

use std::collections::BTreeSet;

use kuducash_domain::account::AccountClass;

mod everyday;
mod minimal;

/// A starter template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateKey {
    Everyday,
    Minimal,
}

/// One category of a template. Parents come before their children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateNode {
    pub slug: &'static str,
    pub parent: Option<&'static str>,
    pub class: AccountClass,
}

pub(crate) const fn income(slug: &'static str) -> TemplateNode {
    TemplateNode {
        slug,
        parent: None,
        class: AccountClass::Income,
    }
}

pub(crate) const fn spending(slug: &'static str, parent: Option<&'static str>) -> TemplateNode {
    TemplateNode {
        slug,
        parent,
        class: AccountClass::Expense,
    }
}

/// The categories of a template, in the spec's order.
#[must_use]
pub fn template(key: TemplateKey) -> &'static [TemplateNode] {
    match key {
        TemplateKey::Everyday => everyday::NODES,
        TemplateKey::Minimal => minimal::NODES,
    }
}

/// Every slug of every template; the message keys are `template.category.<slug>`.
#[must_use]
pub fn all_category_slugs() -> BTreeSet<&'static str> {
    [TemplateKey::Everyday, TemplateKey::Minimal]
        .into_iter()
        .flat_map(|k| template(k).iter().map(|n| n.slug))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(key: TemplateKey) -> Vec<(&'static str, Option<&'static str>, AccountClass)> {
        template(key)
            .iter()
            .map(|n| (n.slug, n.parent, n.class))
            .collect()
    }

    #[test]
    fn everyday_matches_spec_section_3_3() {
        use AccountClass::{Expense as E, Income as I};
        let h = Some("housing");
        let f = Some("food");
        let t = Some("transport");
        let s = Some("shopping");
        let l = Some("leisure");
        assert_eq!(
            tree(TemplateKey::Everyday),
            vec![
                ("salary", None, I),
                ("interest_dividends", None, I),
                ("gifts_received", None, I),
                ("refunds", None, I),
                ("other_income", None, I),
                ("housing", None, E),
                ("rent_mortgage", h, E),
                ("utilities", h, E),
                ("household_supplies", h, E),
                ("food", None, E),
                ("groceries", f, E),
                ("eating_out", f, E),
                ("transport", None, E),
                ("public_transport", t, E),
                ("car_fuel", t, E),
                ("health", None, E),
                ("insurance", None, E),
                ("phone_internet", None, E),
                ("shopping", None, E),
                ("clothing", s, E),
                ("electronics", s, E),
                ("leisure", None, E),
                ("hobbies", l, E),
                ("holidays", l, E),
                ("subscriptions", l, E),
                ("gifts_donations", None, E),
                ("education", None, E),
                ("fees_charges", None, E),
                ("taxes", None, E),
                ("other_spending", None, E),
            ]
        );
    }

    #[test]
    fn minimal_matches_spec_section_3_4() {
        use AccountClass::{Expense as E, Income as I};
        assert_eq!(
            tree(TemplateKey::Minimal),
            vec![
                ("salary", None, I),
                ("other_income", None, I),
                ("housing", None, E),
                ("groceries", None, E),
                ("transport", None, E),
                ("other_spending", None, E),
            ]
        );
    }

    #[test]
    fn parents_precede_children_and_slugs_are_unique() {
        for key in [TemplateKey::Everyday, TemplateKey::Minimal] {
            let mut seen = BTreeSet::new();
            for n in template(key) {
                if let Some(p) = n.parent {
                    assert!(seen.contains(p), "{} before its parent {p}", n.slug);
                    let parent = template(key).iter().find(|x| x.slug == p).unwrap();
                    assert_eq!(parent.class, n.class);
                }
                assert!(seen.insert(n.slug), "duplicate {}", n.slug);
            }
        }
        assert_eq!(all_category_slugs().len(), 30);
    }
}
