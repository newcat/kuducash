//! The register's entry form in the core (FEAT-REGISTER 5–7 and 10, M7b plan decisions 1–3).

use crate::common;

use common::*;
use kuducash_app::Origin;
use kuducash_app::queries::entry::{EntryAmount, EntryForm, EntryLine};
use kuducash_app::queries::sidebar::SignMode;
use kuducash_app::session::{AccountDraft, CommodityChoice, TransactionDraft};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::ids::{AccountId, CommodityId, TransactionId};
use kuducash_domain::price::PriceSource;
use kuducash_domain::transaction::{ReconcileState, Transaction, TransactionError};
use proptest::prelude::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn new_account(
    f: &Fixture,
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    commodity: CommodityId,
) -> AccountId {
    f.session
        .create_account(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse(name).unwrap(),
                class,
                kind: Some(kind),
                commodity: CommodityChoice::Existing(commodity),
                parent: None,
                placeholder: false,
                hidden: false,
                code: None,
                description: None,
                notes: None,
                statement_ref: None,
            },
        )
        .unwrap()
        .value
        .id
}

fn amt(value: Decimal) -> EntryAmount {
    EntryAmount {
        value,
        amount: None,
    }
}

fn line(account: AccountId, value: Decimal) -> EntryLine {
    EntryLine {
        split: None,
        account,
        portion: amt(value),
        memo: String::new(),
    }
}

fn form(account: AccountId, total: Decimal, lines: Vec<EntryLine>) -> EntryForm {
    EntryForm {
        transaction: None,
        account,
        currency: None,
        sign: SignMode::Plain,
        post_date: d(2026, 3, 1),
        number: None,
        description: "REWE Markt".into(),
        total: amt(total),
        memo: String::new(),
        notes: String::new(),
        lines,
    }
}

fn save(f: &Fixture, form: EntryForm) -> Transaction {
    f.session
        .save_entry(Origin::Desktop, form, false)
        .unwrap()
        .value
        .transaction
}

/// (account, value, amount) of every split, in stored order.
fn splits(t: &Transaction) -> Vec<(AccountId, Decimal, Decimal)> {
    t.splits
        .iter()
        .map(|s| (s.account, s.value, s.amount))
        .collect()
}

fn last_entries(f: &Fixture) -> Vec<kuducash_app::history::HistoryRow> {
    f.session
        .history(&kuducash_app::history::HistoryQuery {
            before_seq: None,
            limit: 1,
            filter: kuducash_app::history::HistoryFilter::default(),
        })
        .unwrap()
}

fn stored(f: &Fixture, id: TransactionId) -> Transaction {
    kuducash_app::ports::BookStore::read(f.book(), |r| r.transaction(id))
        .unwrap()
        .unwrap()
}

#[test]
fn feat_register_ac2_saves_checking_to_groceries() {
    let f = Fixture::new();
    let before = f.history_count();
    let t = save(
        &f,
        form(
            f.checking,
            dec!(-42.50),
            vec![line(f.groceries, dec!(-42.50))],
        ),
    );
    assert_eq!(t.currency, f.eur);
    assert_eq!(t.description, "REWE Markt");
    assert_eq!(
        splits(&t),
        vec![
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ]
    );
    assert_eq!(f.history_count(), before + 1);
    let last = last_entries(&f);
    assert_eq!(last[0].summary.key, "history.create_transaction");
}

#[test]
fn feat_register_ac3_money_in_is_a_debit() {
    let f = Fixture::new();
    let t = save(
        &f,
        form(
            f.checking,
            dec!(2400.00),
            vec![line(f.salary, dec!(2400.00))],
        ),
    );
    assert_eq!(
        splits(&t),
        vec![
            (f.checking, dec!(2400.00), dec!(2400.00)),
            (f.salary, dec!(-2400.00), dec!(-2400.00)),
        ]
    );
}

#[test]
fn feat_register_ac4_charge_on_a_credit_card_is_a_credit() {
    let f = Fixture::new();
    let visa = new_account(
        &f,
        "Visa",
        AccountClass::Liability,
        AccountKind::CreditCard,
        f.eur,
    );
    let t = save(
        &f,
        form(visa, dec!(-20.00), vec![line(f.groceries, dec!(-20.00))]),
    );
    assert_eq!(
        splits(&t),
        vec![
            (visa, dec!(-20.00), dec!(-20.00)),
            (f.groceries, dec!(20.00), dec!(20.00)),
        ]
    );
}

#[test]
fn income_register_plain_entry_negates() {
    let f = Fixture::new();
    let plain = save(
        &f,
        form(
            f.salary,
            dec!(2400.00),
            vec![line(f.checking, dec!(2400.00))],
        ),
    );
    assert_eq!(
        splits(&plain),
        vec![
            (f.salary, dec!(-2400.00), dec!(-2400.00)),
            (f.checking, dec!(2400.00), dec!(2400.00)),
        ]
    );
    let mut expert = form(
        f.salary,
        dec!(-2400.00),
        vec![line(f.checking, dec!(-2400.00))],
    );
    expert.sign = SignMode::Expert;
    assert_eq!(splits(&save(&f, expert)), splits(&plain));
}

#[test]
fn feat_register_ac8_unassigned_remainder_is_refused_then_saved() {
    let f = Fixture::new();
    let household = new_account(
        &f,
        "Household",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
    );
    let misc = new_account(
        &f,
        "Household Misc",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
    );
    let mut fm = form(
        f.checking,
        dec!(-100.00),
        vec![
            line(f.groceries, dec!(-70.00)),
            line(household, dec!(-18.00)),
        ],
    );
    let before = f.history_count();
    let err = f
        .session
        .save_entry(Origin::Desktop, fm.clone(), false)
        .unwrap_err();
    assert_eq!(err.code(), "entry.unassigned");
    assert_eq!(f.history_count(), before);
    fm.lines.push(line(misc, dec!(-12.00)));
    let t = save(&f, fm);
    assert_eq!(
        splits(&t),
        vec![
            (f.checking, dec!(-100.00), dec!(-100.00)),
            (f.groceries, dec!(70.00), dec!(70.00)),
            (household, dec!(18.00), dec!(18.00)),
            (misc, dec!(12.00), dec!(12.00)),
        ]
    );
}

#[test]
fn over_assigned_remainder_is_refused_too() {
    let f = Fixture::new();
    let fm = form(
        f.checking,
        dec!(-100.00),
        vec![
            line(f.groceries, dec!(-70.00)),
            line(f.salary, dec!(-40.00)),
        ],
    );
    let err = f
        .session
        .save_entry(Origin::Desktop, fm, false)
        .unwrap_err();
    assert_eq!(err.code(), "entry.unassigned");
}

#[test]
fn feat_register_ac10_currency_transfer_stores_rule_12_and_records_the_price() {
    let f = Fixture::new();
    let mut fm = form(
        f.checking,
        dec!(-920.00),
        vec![EntryLine {
            split: None,
            account: f.savings_us,
            portion: EntryAmount {
                value: dec!(-920.00),
                amount: Some(dec!(-1000.00)),
            },
            memo: String::new(),
        }],
    );
    fm.post_date = d(2026, 11, 28);
    let t = save(&f, fm);
    assert_eq!(
        splits(&t),
        vec![
            (f.checking, dec!(-920.00), dec!(-920.00)),
            (f.savings_us, dec!(920.00), dec!(1000.00)),
        ]
    );
    let prices = f.prices_for(t.id);
    assert_eq!(prices.len(), 1);
    assert_eq!(
        (prices[0].commodity, prices[0].currency, prices[0].value),
        (f.usd, f.eur, dec!(0.92))
    );
    assert_eq!(prices[0].source, PriceSource::Transaction);
    assert_eq!(prices[0].date, d(2026, 11, 28));
}

#[test]
fn security_register_entry_uses_the_default_currency() {
    let f = Fixture::new();
    let mut fm = form(
        f.acme_shares,
        dec!(1000.00),
        vec![line(f.checking, dec!(1000.00))],
    );
    fm.total.amount = Some(dec!(5.0000));
    let t = save(&f, fm);
    assert_eq!(t.currency, f.eur);
    assert_eq!(
        splits(&t),
        vec![
            (f.acme_shares, dec!(1000.00), dec!(5.0000)),
            (f.checking, dec!(-1000.00), dec!(-1000.00)),
        ]
    );
}

#[test]
fn feat_register_ac21_placeholder_account_is_refused() {
    let f = Fixture::new();
    let err = f
        .session
        .save_entry(
            Origin::Desktop,
            form(f.food, dec!(10.00), vec![line(f.checking, dec!(10.00))]),
            false,
        )
        .unwrap_err();
    match err {
        kuducash_app::AppError::Transaction(v) => assert!(
            v.iter()
                .any(|e| matches!(e, TransactionError::PlaceholderAccount { .. }))
        ),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn zero_amount_is_allowed() {
    let f = Fixture::new();
    let t = save(
        &f,
        form(f.checking, dec!(0), vec![line(f.groceries, dec!(0))]),
    );
    assert!(t.splits.iter().all(|s| s.value.is_zero()));
}

fn draft_txn(f: &Fixture, splits: &[(AccountId, Decimal, Decimal)]) -> TransactionDraft {
    draft(f.eur, d(2026, 3, 1), "REWE Markt", splits)
}

#[test]
fn edit_keeps_split_ids_states_actions_and_notes() {
    let f = Fixture::new();
    let mut dr = draft_txn(
        &f,
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    dr.notes = Some("n".into());
    dr.splits[0].reconcile = ReconcileState::Cleared;
    dr.splits[0].action = Some("ATM".into());
    let t = f
        .session
        .create_transaction(Origin::Desktop, dr)
        .unwrap()
        .value;
    let mut fm = f
        .session
        .entry_form(t.id, f.checking, SignMode::Plain)
        .unwrap()
        .form;
    assert_eq!(fm.notes, "n");
    assert_eq!(fm.total.value, dec!(-42.50));
    fm.total.value = dec!(-50.00);
    fm.lines[0].portion.value = dec!(-50.00);
    let edited = f
        .session
        .save_entry(Origin::Desktop, fm, false)
        .unwrap()
        .value;
    assert!(!edited.reconciled_split_changed);
    let new = stored(&f, t.id);
    assert_eq!(
        new.splits.iter().map(|s| s.id).collect::<Vec<_>>(),
        t.splits.iter().map(|s| s.id).collect::<Vec<_>>()
    );
    assert_eq!(new.splits[0].reconcile, ReconcileState::Cleared);
    assert_eq!(new.splits[0].action.as_deref(), Some("ATM"));
    assert_eq!(new.splits[0].value, dec!(-50.00));
    assert_eq!(new.notes.as_deref(), Some("n"));
    assert_eq!(new.entered_at, t.entered_at);
    let last = last_entries(&f);
    assert_eq!(last[0].summary.key, "history.update_transaction");
}

#[test]
fn feat_register_ac42_notes_are_saved_on_the_transaction_and_memos_stay_empty() {
    let f = Fixture::new();
    let mut fm = form(
        f.checking,
        dec!(-42.50),
        vec![line(f.groceries, dec!(-42.50))],
    );
    fm.notes = "Weekly\nshop".into();
    let t = save(&f, fm);
    let t = stored(&f, t.id);
    assert_eq!(t.notes.as_deref(), Some("Weekly\nshop"));
    assert!(t.splits.iter().all(|s| s.memo.is_empty()));
}

#[test]
fn notes_of_only_whitespace_are_stored_as_none() {
    let f = Fixture::new();
    let mut fm = form(
        f.checking,
        dec!(-42.50),
        vec![line(f.groceries, dec!(-42.50))],
    );
    fm.notes = " \n ".into();
    let t = save(&f, fm);
    assert_eq!(stored(&f, t.id).notes, None);
}

#[test]
fn feat_register_ac43_saving_a_simple_edit_keeps_both_memos() {
    let f = Fixture::new();
    let mut dr = draft_txn(
        &f,
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    dr.splits[0].memo = "card 4711".into();
    dr.splits[1].memo = "milk".into();
    let t = f
        .session
        .create_transaction(Origin::Desktop, dr)
        .unwrap()
        .value;
    let fm = f
        .session
        .entry_form(t.id, f.checking, SignMode::Plain)
        .unwrap()
        .form;
    f.session.save_entry(Origin::Desktop, fm, false).unwrap();
    let new = stored(&f, t.id);
    let memos: Vec<&str> = new.splits.iter().map(|s| s.memo.as_str()).collect();
    assert_eq!(memos, vec!["card 4711", "milk"]);
}

#[test]
fn edit_removes_dropped_lines_and_adds_new_ones_not_reconciled() {
    let f = Fixture::new();
    let mut dr = draft_txn(
        &f,
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    dr.splits[1].reconcile = ReconcileState::Cleared;
    let t = f
        .session
        .create_transaction(Origin::Desktop, dr)
        .unwrap()
        .value;
    let mut fm = f
        .session
        .entry_form(t.id, f.checking, SignMode::Plain)
        .unwrap()
        .form;
    fm.lines = vec![line(f.salary, dec!(-42.50))];
    save(&f, fm);
    let new = stored(&f, t.id);
    assert_eq!(new.splits.len(), 2);
    assert_eq!(new.splits[0].id, t.splits[0].id);
    assert_eq!(new.splits[1].account, f.salary);
    assert_ne!(new.splits[1].id, t.splits[1].id);
    assert_eq!(new.splits[1].reconcile, ReconcileState::NotReconciled);
}

#[test]
fn feat_register_ac16_edit_of_a_reconciled_split_flags_it() {
    let f = Fixture::new();
    let mut dr = draft_txn(
        &f,
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    dr.splits[0].reconcile = ReconcileState::Reconciled { on: d(2026, 3, 2) };
    let t = f
        .session
        .create_transaction(Origin::Desktop, dr)
        .unwrap()
        .value;
    let view = f
        .session
        .entry_form(t.id, f.checking, SignMode::Plain)
        .unwrap();
    assert!(view.reconciled);
    let groceries_view = f
        .session
        .entry_form(t.id, f.groceries, SignMode::Plain)
        .unwrap();
    assert!(!groceries_view.reconciled);
    let mut fm = view.form;
    fm.total.value = dec!(-40.00);
    fm.lines[0].portion.value = dec!(-40.00);
    let edited = f
        .session
        .save_entry(Origin::Desktop, fm, false)
        .unwrap()
        .value;
    assert!(edited.reconciled_split_changed);
}

#[test]
fn entry_form_puts_further_own_splits_into_lines() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft_txn(
                &f,
                &[
                    (f.checking, dec!(-60), dec!(-60)),
                    (f.checking, dec!(-40), dec!(-40)),
                    (f.groceries, dec!(100), dec!(100)),
                ],
            ),
        )
        .unwrap()
        .value;
    let fm = f
        .session
        .entry_form(t.id, f.checking, SignMode::Plain)
        .unwrap()
        .form;
    assert_eq!(fm.total.value, dec!(-60));
    assert_eq!(
        fm.lines
            .iter()
            .map(|l| (l.account, l.portion.value))
            .collect::<Vec<_>>(),
        vec![(f.checking, dec!(40)), (f.groceries, dec!(-100))]
    );
    let assigned: Decimal = fm.lines.iter().map(|l| l.portion.value).sum();
    assert_eq!(fm.total.value - assigned, Decimal::ZERO);
}

#[test]
fn entry_form_fills_amounts_in_other_commodities() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft_txn(
                &f,
                &[
                    (f.checking, dec!(-920.00), dec!(-920.00)),
                    (f.savings_us, dec!(920.00), dec!(1000.00)),
                ],
            ),
        )
        .unwrap()
        .value;
    let fm = f
        .session
        .entry_form(t.id, f.checking, SignMode::Plain)
        .unwrap()
        .form;
    assert_eq!(fm.total.amount, None);
    assert_eq!(
        fm.lines[0].portion,
        EntryAmount {
            value: dec!(-920.00),
            amount: Some(dec!(-1000.00))
        }
    );
}

/// Review Focus 1 (final review): the form says which currency its values are in, so a
/// register in another commodity can show and send the amounts it doesn't hold itself.
#[test]
fn entry_form_carries_the_transaction_currency() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft_txn(
                &f,
                &[
                    (f.checking, dec!(-100.00), dec!(-100.00)),
                    (f.savings_us, dec!(100.00), dec!(110.00)),
                ],
            ),
        )
        .unwrap()
        .value;
    let fm = f
        .session
        .entry_form(t.id, f.savings_us, SignMode::Plain)
        .unwrap()
        .form;
    assert_eq!(fm.currency, Some(f.eur));
    assert_eq!(
        fm.total,
        EntryAmount {
            value: dec!(100.00),
            amount: Some(dec!(110.00))
        }
    );
    // Saved unchanged, nothing moves: USD 110 stays USD 110.
    let saved = save(&f, fm);
    assert_eq!(
        splits(&saved),
        vec![
            (f.savings_us, dec!(100.00), dec!(110.00)),
            (f.checking, dec!(-100.00), dec!(-100.00)),
        ]
    );
}

/// A copy (Duplicate, QuickFill) keeps the currency of the transaction it came from.
#[test]
fn a_new_entry_in_a_given_currency_is_stored_in_it() {
    let f = Fixture::new();
    let mut fm = form(
        f.savings_us,
        dec!(100.00),
        vec![line(f.checking, dec!(100.00))],
    );
    fm.currency = Some(f.eur);
    fm.total.amount = Some(dec!(110.00));
    let t = save(&f, fm);
    assert_eq!(t.currency, f.eur);
    assert_eq!(
        splits(&t),
        vec![
            (f.savings_us, dec!(100.00), dec!(110.00)),
            (f.checking, dec!(-100.00), dec!(-100.00)),
        ]
    );
}

#[test]
fn a_new_entry_currency_must_be_a_currency() {
    let f = Fixture::new();
    let mut fm = form(
        f.checking,
        dec!(-10.00),
        vec![line(f.savings_us, dec!(-10.00))],
    );
    fm.currency = Some(f.acme);
    assert!(f.session.save_entry(Origin::Desktop, fm, false).is_err());
}

#[test]
fn entry_form_of_a_voided_transaction_is_refused() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft_txn(
                &f,
                &[
                    (f.checking, dec!(-1), dec!(-1)),
                    (f.groceries, dec!(1), dec!(1)),
                ],
            ),
        )
        .unwrap()
        .value;
    f.session
        .void_transaction(Origin::Desktop, t.id, "x")
        .unwrap();
    let err = f
        .session
        .entry_form(t.id, f.checking, SignMode::Plain)
        .unwrap_err();
    match err {
        kuducash_app::AppError::Transaction(v) => {
            assert_eq!(v, vec![TransactionError::VoidedNotEditable]);
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn entry_form_for_an_account_outside_the_transaction_is_refused() {
    let f = Fixture::new();
    let t = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft_txn(
                &f,
                &[
                    (f.checking, dec!(-1), dec!(-1)),
                    (f.groceries, dec!(1), dec!(1)),
                ],
            ),
        )
        .unwrap()
        .value;
    let err = f
        .session
        .entry_form(t.id, f.salary, SignMode::Plain)
        .unwrap_err();
    assert_eq!(err.code(), "entry.account_not_in_transaction");
}

// --- Properties -----------------------------------------------------------------------

fn cents(n: i64) -> Decimal {
    Decimal::new(n, 2)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

    /// Review Focus 1: saving an unchanged form leaves the transaction as it was.
    #[test]
    fn entry_form_round_trips_losslessly(
        parts in proptest::collection::vec(-100_000i64..100_000, 1..5),
        usd in 1i64..100_000,
        expert in any::<bool>(),
        cleared in any::<bool>(),
    ) {
        let f = Fixture::new();
        let accounts = [f.groceries, f.salary, f.checking, f.groceries];
        let mut rows: Vec<(AccountId, Decimal, Decimal)> = parts
            .iter()
            .enumerate()
            .map(|(i, p)| (accounts[i % accounts.len()], cents(*p), cents(*p)))
            .collect();
        let sum: Decimal = rows.iter().map(|r| r.1).sum();
        // The balancing split goes to Savings US in USD with its own amount.
        let back = -sum;
        let usd_amount = if back.is_zero() { Decimal::ZERO } else if back.is_sign_negative() { -cents(usd) } else { cents(usd) };
        rows.push((f.savings_us, back, usd_amount));
        let mut dr = draft_txn(&f, &rows);
        dr.notes = Some("kept".into());
        if cleared { dr.splits[0].reconcile = ReconcileState::Cleared; }
        dr.splits[0].action = Some("A".into());
        let t = f.session.create_transaction(Origin::Desktop, dr).unwrap().value;
        let prices = f.prices_for(t.id);
        let sign = if expert { SignMode::Expert } else { SignMode::Plain };
        for account in [rows[0].0, f.savings_us] {
            let fm = f.session.entry_form(t.id, account, sign).unwrap().form;
            let saved = f.session.save_entry(Origin::Desktop, fm, false).unwrap().value.transaction;
            let mut want = t.clone();
            let mut got = saved.clone();
            // This account's split moves to the front; the order is all that may change.
            want.splits.sort_by_key(|s| s.id);
            got.splits.sort_by_key(|s| s.id);
            prop_assert_eq!(&got, &want);
            prop_assert_eq!(stored(&f, t.id).splits.len(), t.splits.len());
            prop_assert_eq!(f.prices_for(t.id), prices.clone());
        }
    }

    /// FEAT-REGISTER-AC9: whatever the form says, nothing unbalanced is stored, and no
    /// account is created.
    #[test]
    fn feat_register_ac9_save_entry_never_stores_an_unbalanced_transaction(
        total in -10_000i64..10_000,
        lines in proptest::collection::vec((0usize..5, -10_000i64..10_000), 0..5),
        own in 0usize..5,
    ) {
        let f = Fixture::new();
        let pool = [f.checking, f.groceries, f.salary, f.food, f.savings_us];
        let accounts_before = kuducash_app::ports::BookStore::read(f.book(), |r| r.accounts()).unwrap().len();
        let fm = form(
            pool[own],
            cents(total),
            lines.iter().map(|(a, v)| line(pool[*a], cents(*v))).collect(),
        );
        let before = f.history_count();
        match f.session.save_entry(Origin::Desktop, fm, false) {
            Ok(c) => {
                let t = stored(&f, c.value.transaction.id);
                let sum: Decimal = t.splits.iter().map(|s| s.value).sum();
                prop_assert_eq!(sum, Decimal::ZERO);
            }
            Err(_) => prop_assert_eq!(f.history_count(), before),
        }
        prop_assert_eq!(kuducash_app::ports::BookStore::read(f.book(), |r| r.accounts()).unwrap().len(), accounts_before);
    }
}

// --- Conversion suggestions (decision 5) ----------------------------------------------

use kuducash_app::queries::conversion::{Conversion, ConversionRequest};
use kuducash_app::session::PriceDraft;

fn price(f: &Fixture, commodity: CommodityId, date: jiff::civil::Date, value: Decimal) {
    f.session
        .set_price(
            Origin::Desktop,
            PriceDraft {
                commodity,
                currency: f.eur,
                date,
                value,
                source: PriceSource::User,
            },
            None,
        )
        .unwrap();
}

fn convert(
    f: &Fixture,
    commodity: CommodityId,
    value: Option<Decimal>,
    amount: Option<Decimal>,
) -> Result<Option<Conversion>, kuducash_app::AppError> {
    f.session.suggest_conversion(ConversionRequest {
        commodity,
        currency: f.eur,
        date: d(2026, 11, 28),
        value,
        amount,
    })
}

#[test]
fn feat_register_ac10_suggests_1000_usd_from_the_rate_of_2026_11_20() {
    let f = Fixture::new();
    price(&f, f.usd, d(2026, 11, 20), dec!(0.92));
    let c = convert(&f, f.usd, Some(dec!(920.00)), None)
        .unwrap()
        .unwrap();
    assert_eq!(
        c,
        Conversion {
            rate: dec!(0.92),
            rate_date: d(2026, 11, 20),
            value: dec!(920.00),
            amount: dec!(1000.00),
        }
    );
}

#[test]
fn feat_register_ac10_no_price_means_no_suggestion() {
    let f = Fixture::new();
    assert_eq!(convert(&f, f.usd, Some(dec!(920.00)), None).unwrap(), None);
}

#[test]
fn suggestion_from_shares_fills_the_value() {
    let f = Fixture::new();
    price(&f, f.acme, d(2026, 11, 1), dec!(200));
    let c = convert(&f, f.acme, None, Some(dec!(5.0000)))
        .unwrap()
        .unwrap();
    assert_eq!((c.value, c.amount), (dec!(1000.00), dec!(5.0000)));
}

#[test]
fn suggestion_rounds_half_even_to_the_target_scale() {
    let f = Fixture::new();
    price(&f, f.usd, d(2026, 11, 20), dec!(0.92));
    // 1.00 / 0.92 = 1.0869… → 1.09
    let c = convert(&f, f.usd, Some(dec!(1.00)), None).unwrap().unwrap();
    assert_eq!(c.amount, dec!(1.09));
    // Magnitudes: the sign is the form's business.
    let c = convert(&f, f.usd, Some(dec!(-920.00)), None)
        .unwrap()
        .unwrap();
    assert_eq!(c.amount, dec!(1000.00));
}

#[test]
fn conversion_request_needs_exactly_one_side() {
    let f = Fixture::new();
    for (v, a) in [(None, None), (Some(dec!(1)), Some(dec!(1)))] {
        let err = convert(&f, f.usd, v, a).unwrap_err();
        assert_eq!(err.code(), "entry.conversion_request");
    }
}

// --- QuickFill (decision 6) -----------------------------------------------------------

fn txn(
    f: &Fixture,
    date: jiff::civil::Date,
    desc: &str,
    splits: &[(AccountId, Decimal)],
) -> Transaction {
    let rows: Vec<_> = splits.iter().map(|(a, v)| (*a, *v, *v)).collect();
    f.session
        .create_transaction(Origin::Desktop, draft(f.eur, date, desc, &rows))
        .unwrap()
        .value
}

fn suggest(f: &Fixture, account: AccountId, q: &str) -> Vec<String> {
    f.session.description_suggestions(account, q, 8).unwrap()
}

#[test]
fn feat_register_ac38_suggestions_match_word_prefixes_accent_insensitively() {
    let f = Fixture::new();
    for desc in ["REWE Markt", "Café Rewe", "Rewind Records", "Sparkasse"] {
        txn(
            &f,
            d(2026, 3, 1),
            desc,
            &[(f.checking, dec!(-1)), (f.groceries, dec!(1))],
        );
    }
    let mut got = suggest(&f, f.checking, "rew");
    got.sort();
    assert_eq!(got, vec!["Café Rewe", "REWE Markt", "Rewind Records"]);
    assert_eq!(suggest(&f, f.checking, "cafe re"), vec!["Café Rewe"]);
    assert_eq!(suggest(&f, f.checking, "markt rewe"), vec!["REWE Markt"]);
    assert!(suggest(&f, f.checking, "").is_empty());
    assert!(suggest(&f, f.checking, "  ").is_empty());
    assert!(suggest(&f, f.checking, "ewe").is_empty());
}

#[test]
fn suggestions_rank_this_account_then_uses_then_recency_and_stop_at_8() {
    let f = Fixture::new();
    let visa = new_account(
        &f,
        "Visa",
        AccountClass::Liability,
        AccountKind::CreditCard,
        f.eur,
    );
    for day in 1..=5 {
        txn(
            &f,
            d(2026, 3, day),
            "REWE City",
            &[(visa, dec!(-1)), (f.groceries, dec!(1))],
        );
    }
    for day in 1..=2 {
        txn(
            &f,
            d(2026, 3, day),
            "REWE Markt",
            &[(f.checking, dec!(-1)), (f.groceries, dec!(1))],
        );
    }
    txn(
        &f,
        d(2026, 3, 9),
        "REWE Neu",
        &[(visa, dec!(-1)), (f.groceries, dec!(1))],
    );
    // In Checking: its own first, then uses (City 5 > Neu 1).
    assert_eq!(
        suggest(&f, f.checking, "rewe"),
        vec!["REWE Markt", "REWE City", "REWE Neu"]
    );
    // In Visa: City (5 uses) before Neu (1 use, but newer); Markt isn't in Visa.
    assert_eq!(
        suggest(&f, visa, "rewe"),
        vec!["REWE City", "REWE Neu", "REWE Markt"]
    );
    // Equal uses: the newer first.
    txn(
        &f,
        d(2026, 3, 10),
        "REWE Alt",
        &[(visa, dec!(-1)), (f.groceries, dec!(1))],
    );
    assert_eq!(suggest(&f, visa, "rewe")[1..3], ["REWE Alt", "REWE Neu"]);
    for n in 0..12 {
        txn(
            &f,
            d(2026, 4, 1),
            &format!("Shop {n}"),
            &[(f.checking, dec!(-1)), (f.groceries, dec!(1))],
        );
    }
    assert_eq!(suggest(&f, f.checking, "shop").len(), 8);
}

#[test]
fn feat_register_ac38_quickfill_copies_note_and_memos() {
    let f = Fixture::new();
    let mut dr = draft(
        f.eur,
        d(2026, 3, 1),
        "REWE Markt",
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    dr.splits[0].memo = "card".into();
    dr.splits[1].memo = "milk".into();
    dr.notes = Some("weekly".into());
    dr.number = Some("17".into());
    f.session.create_transaction(Origin::Desktop, dr).unwrap();
    let fm = f
        .session
        .quickfill(f.checking, SignMode::Plain, "REWE Markt")
        .unwrap()
        .unwrap();
    assert_eq!(fm.transaction, None);
    assert_eq!(fm.number, None);
    assert_eq!(fm.total.value, dec!(-42.50));
    assert_eq!(fm.notes, "weekly");
    assert_eq!(fm.memo, "card");
    assert_eq!(fm.lines.len(), 1);
    assert_eq!(fm.lines[0].memo, "milk");
    assert_eq!(fm.lines[0].split, None);
    assert_eq!(
        (fm.lines[0].account, fm.lines[0].portion.value),
        (f.groceries, dec!(-42.50))
    );
}

#[test]
fn feat_register_ac7_quickfill_copies_three_splits_exactly() {
    let f = Fixture::new();
    let household = new_account(
        &f,
        "Household",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
    );
    txn(
        &f,
        d(2026, 3, 1),
        "IKEA",
        &[
            (f.checking, dec!(-100.00)),
            (f.groceries, dec!(70.00)),
            (household, dec!(30.00)),
        ],
    );
    let fm = f
        .session
        .quickfill(f.checking, SignMode::Plain, "IKEA")
        .unwrap()
        .unwrap();
    assert_eq!(fm.total.value, dec!(-100.00));
    assert_eq!(
        fm.lines
            .iter()
            .map(|l| (l.account, l.portion.value))
            .collect::<Vec<_>>(),
        vec![(f.groceries, dec!(-70.00)), (household, dec!(-30.00))]
    );
}

#[test]
fn quickfill_prefers_a_source_in_this_account() {
    let f = Fixture::new();
    txn(
        &f,
        d(2026, 3, 1),
        "REWE Markt",
        &[(f.checking, dec!(-10)), (f.groceries, dec!(10))],
    );
    let savings = new_account(&f, "Savings", AccountClass::Asset, AccountKind::Bank, f.eur);
    txn(
        &f,
        d(2026, 3, 5),
        "REWE Markt",
        &[(savings, dec!(-99)), (f.groceries, dec!(99))],
    );
    let fm = f
        .session
        .quickfill(f.checking, SignMode::Plain, "REWE Markt")
        .unwrap()
        .unwrap();
    assert_eq!(fm.total.value, dec!(-10));
    assert_eq!(fm.account, f.checking);
}

#[test]
fn quickfill_from_another_account_maps_the_same_class_split() {
    let f = Fixture::new();
    let visa = new_account(
        &f,
        "Visa",
        AccountClass::Liability,
        AccountKind::CreditCard,
        f.eur,
    );
    txn(
        &f,
        d(2026, 3, 1),
        "Kiosk",
        &[(visa, dec!(-4.20)), (f.groceries, dec!(4.20))],
    );
    assert_eq!(
        f.session
            .quickfill(f.checking, SignMode::Plain, "Kiosk")
            .unwrap(),
        None
    );
    let savings = new_account(&f, "Savings", AccountClass::Asset, AccountKind::Bank, f.eur);
    txn(
        &f,
        d(2026, 3, 2),
        "Bakery",
        &[(savings, dec!(-3.10)), (f.groceries, dec!(3.10))],
    );
    let fm = f
        .session
        .quickfill(f.checking, SignMode::Plain, "Bakery")
        .unwrap()
        .unwrap();
    assert_eq!(fm.account, f.checking);
    assert_eq!(fm.total.value, dec!(-3.10));
    assert_eq!(
        fm.lines
            .iter()
            .map(|l| (l.account, l.portion.value))
            .collect::<Vec<_>>(),
        vec![(f.groceries, dec!(-3.10))]
    );
}

#[test]
fn quickfill_ignores_voided_sources() {
    let f = Fixture::new();
    let t = txn(
        &f,
        d(2026, 3, 1),
        "REWE Markt",
        &[(f.checking, dec!(-10)), (f.groceries, dec!(10))],
    );
    f.session
        .void_transaction(Origin::Desktop, t.id, "x")
        .unwrap();
    assert_eq!(
        f.session
            .quickfill(f.checking, SignMode::Plain, "REWE Markt")
            .unwrap(),
        None
    );
    assert!(suggest(&f, f.checking, "rewe").is_empty());
}

#[test]
fn quickfill_of_an_unknown_description_is_none() {
    let f = Fixture::new();
    assert_eq!(
        f.session
            .quickfill(f.checking, SignMode::Plain, "Nope")
            .unwrap(),
        None
    );
}

/// Final review: Tab takes the first suggestion, so what the user typed in full comes
/// first, ahead of a longer description used more often.
#[test]
fn an_exactly_typed_description_is_suggested_first() {
    let f = Fixture::new();
    for day in 1..=3 {
        txn(
            &f,
            d(2026, 3, day),
            "Rent garage",
            &[(f.checking, dec!(-1)), (f.groceries, dec!(1))],
        );
    }
    txn(
        &f,
        d(2026, 2, 1),
        "Rent",
        &[(f.checking, dec!(-1)), (f.groceries, dec!(1))],
    );
    assert_eq!(suggest(&f, f.checking, "rent"), vec!["Rent", "Rent garage"]);
    assert_eq!(suggest(&f, f.checking, "ren"), vec!["Rent garage", "Rent"]);
}

/// A checking-account transaction whose Checking split carries a bank reference.
fn with_bank_ref(f: &Fixture) -> Transaction {
    let mut dr = draft(
        f.eur,
        d(2026, 3, 1),
        "REWE Markt",
        &[
            (f.checking, dec!(-42.50), dec!(-42.50)),
            (f.groceries, dec!(42.50), dec!(42.50)),
        ],
    );
    dr.number = Some("17".into());
    let mut t = f
        .session
        .create_transaction(Origin::Desktop, dr)
        .unwrap()
        .value;
    t.splits[0].bank_ref = Some("F-1".into());
    f.book().write(|w| w.replace_transaction(&t)).unwrap();
    t
}

#[test]
fn feat_import_bank_ac31_quickfill_and_duplicate_dont_copy_the_bank_reference() {
    let f = Fixture::new();
    with_bank_ref(&f);
    let fm = f
        .session
        .quickfill(f.checking, SignMode::Plain, "REWE Markt")
        .unwrap()
        .unwrap();
    let created = save(&f, fm);
    assert!(created.splits.iter().all(|s| s.bank_ref.is_none()));
    // The duplicate path creates from a draft without split ids.
    let dup = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 3, 2),
                "REWE Markt",
                &[
                    (f.checking, dec!(-42.50), dec!(-42.50)),
                    (f.groceries, dec!(42.50), dec!(42.50)),
                ],
            ),
        )
        .unwrap()
        .value;
    assert!(dup.splits.iter().all(|s| s.bank_ref.is_none()));
}
