//! FEAT-OVERVIEW: the Overview queries in the core.
mod common;

use common::*;
use jiff::civil::Date;
use ocash_app::queries::overview::OverviewPeriod;
use ocash_app::queries::report::{BarKind, ReportSide};
use ocash_app::queries::search::{SearchCriteria, SearchSort, SearchSortKey};
use ocash_app::queries::sidebar::SignMode;
use ocash_app::session::PriceDraft;
use ocash_app::{AppError, Origin};
use ocash_domain::account::{Account, AccountClass, AccountKind, AccountName, Statement};
use ocash_domain::ids::{AccountId, CommodityId};
use ocash_domain::money::Commodity;
use ocash_domain::money::Money;
use ocash_domain::price::{PriceSource, ValuationStatus};
use ocash_domain::report::{ReportPeriod, YearMonth};
use rust_decimal_macros::dec;
use uuid::Uuid;

fn today() -> Date {
    d(2026, 12, 11)
}

fn add(f: &Fixture, day: Date, description: &str) -> ocash_domain::ids::TransactionId {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                day,
                description,
                &[
                    (f.checking, dec!(-5), dec!(-5)),
                    (f.groceries, dec!(5), dec!(5)),
                ],
            ),
        )
        .unwrap()
        .value
        .id
}

fn default_criteria() -> SearchCriteria {
    SearchCriteria {
        terms: Vec::new(),
        close_matches: false,
        from: None,
        to: None,
        account: None,
        amount_from: None,
        amount_to: None,
        status: None,
        sort: SearchSort {
            key: SearchSortKey::Date,
            descending: true,
        },
        language: "en".into(),
        sign: SignMode::Plain,
    }
}

#[test]
fn feat_overview_ac9_recently_added_lists_ten_newest_entered() {
    let f = Fixture::new();
    for i in 0..11 {
        f.clock.set(&format!("2026-03-01T08:{:02}:00Z", i));
        add(&f, d(2026, 12, 1 + i as i8), &format!("T{i}"));
    }
    f.clock.set("2026-03-01T09:00:00Z");
    let last = add(&f, d(2025, 1, 5), "Old date");
    let rows = f.session.recent_transactions(today(), 10).unwrap();
    assert_eq!(rows.len(), 10);
    assert_eq!(rows[0].transaction, last);
    // FEAT-SEARCH 4.7: the first asset or liability account of the transaction.
    assert_eq!(rows[0].open_account, f.checking);
    assert_eq!(rows[1].description[0].text, "T10");
}

#[test]
fn recent_rows_match_search_rows() {
    let f = Fixture::new();
    for i in 0..4 {
        f.clock.set(&format!("2026-03-01T08:{:02}:00Z", i));
        add(&f, d(2026, 12, 10 + i as i8), &format!("T{i}"));
    }
    let recent = f.session.recent_transactions(today(), 10).unwrap();
    let all = f
        .session
        .search_page(&default_criteria(), today(), 0, 500)
        .unwrap();
    assert_eq!(recent.len(), 4);
    for row in &recent {
        let same = all
            .rows
            .iter()
            .find(|r| r.transaction == row.transaction)
            .unwrap();
        assert_eq!(row, same);
    }
}

#[test]
fn voided_transaction_is_listed_as_voided() {
    let f = Fixture::new();
    let id = add(&f, d(2026, 12, 1), "Oops");
    f.session
        .void_transaction(Origin::Desktop, id, "oops")
        .unwrap();
    let rows = f.session.recent_transactions(today(), 10).unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].voided);
}

#[test]
fn limit_51_is_refused() {
    let f = Fixture::new();
    for limit in [0, 51] {
        assert!(matches!(
            f.session.recent_transactions(today(), limit),
            Err(AppError::InvalidRequest {
                code: "overview.limit"
            })
        ));
    }
    assert!(f.session.recent_transactions(today(), 50).is_ok());
}

// --- Needs attention (FEAT-OVERVIEW 3) ---

/// The attention tests' today; book thresholds are the defaults (7 days securities, 3
/// days currencies).
fn att_today() -> Date {
    d(2026, 12, 9)
}

fn add_security(f: &Fixture, n: u128, symbol: &str, hidden: bool) -> (CommodityId, AccountId) {
    let c = Commodity::security(
        CommodityId::from_uuid(Uuid::from_u128(300 + n)),
        "XETRA",
        symbol,
        symbol,
        3,
    )
    .unwrap();
    let mut a = Account::new(
        AccountId::from_uuid(Uuid::from_u128(300 + n)),
        AccountName::parse(symbol).unwrap(),
        AccountClass::Asset,
        Some(AccountKind::Investment),
        &c,
        None,
    )
    .unwrap();
    a.hidden = hidden;
    f.book()
        .write(|w| {
            w.insert_commodity(&c)?;
            w.insert_account(&a)
        })
        .unwrap();
    (c.id(), a.id)
}

/// Moves `quantity` into `account` for no money, so no price derives from it.
fn hold(f: &Fixture, account: AccountId, quantity: rust_decimal::Decimal) {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 10, 1),
                "Gift",
                &[(account, dec!(0), quantity), (f.checking, dec!(0), dec!(0))],
            ),
        )
        .unwrap();
}

fn put(f: &Fixture, commodity: CommodityId, date: Date, value: rust_decimal::Decimal) {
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

/// Holds 10 USD on `savings_us` (a held currency).
fn hold_usd(f: &Fixture) {
    hold(f, f.savings_us, dec!(10));
}

#[test]
fn feat_overview_ac4_held_security_without_price_is_missing() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE", false);
    hold(&f, acct, dec!(10.0000));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.missing_prices, vec![vwce]);
    assert!(a.stale_prices.is_empty());
}

#[test]
fn feat_overview_ac5_stale_prices_with_ages() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE", false);
    hold(&f, acct, dec!(10));
    hold_usd(&f);
    put(&f, vwce, d(2026, 11, 1), dec!(95.2));
    put(&f, f.usd, d(2026, 12, 4), dec!(0.92));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.missing_prices.is_empty());
    let got: Vec<_> = a
        .stale_prices
        .iter()
        .map(|s| (s.commodity, s.age_days))
        .collect();
    assert_eq!(got, vec![(vwce, 38), (f.usd, 5)]);
}

#[test]
fn feat_overview_ac6_pending_statement_listed() {
    let f = Fixture::new();
    f.session
        .start_reconciliation(
            Origin::Desktop,
            f.checking,
            ocash_app::reconcile::StatementInput {
                date: d(2026, 11, 30),
                balance: dec!(100.00),
                sign: SignMode::Plain,
            },
        )
        .unwrap();
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.reconciliations.len(), 1);
    assert_eq!(a.reconciliations[0].account, f.checking);
    assert_eq!(a.reconciliations[0].statement_date, d(2026, 11, 30));
}

#[test]
fn reconciliations_follow_tree_order() {
    let f = Fixture::new();
    let stmt = |date| ocash_app::reconcile::StatementInput {
        date,
        balance: dec!(1),
        sign: SignMode::Plain,
    };
    // "Checking" sorts before "Savings US" by name.
    f.session
        .start_reconciliation(Origin::Desktop, f.savings_us, stmt(d(2026, 11, 1)))
        .unwrap();
    f.session
        .start_reconciliation(Origin::Desktop, f.checking, stmt(d(2026, 11, 2)))
        .unwrap();
    let a = f.session.overview_attention(att_today()).unwrap();
    let ids: Vec<_> = a.reconciliations.iter().map(|r| r.account).collect();
    assert_eq!(ids, vec![f.checking, f.savings_us]);
}

#[test]
fn feat_overview_ac7_coming_up_counts_next_7_days() {
    let f = Fixture::new();
    for (i, day) in [16, 10, 13, 12, 19].into_iter().enumerate() {
        f.clock.set(&format!("2026-03-01T08:{:02}:00Z", i));
        add(&f, d(2026, 12, day), &format!("T{day}"));
    }
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.coming_up_total, 4);
    let dates: Vec<_> = a.coming_up.iter().map(|r| r.post_date).collect();
    assert_eq!(
        dates,
        vec![d(2026, 12, 10), d(2026, 12, 12), d(2026, 12, 13)]
    );
    let mut c = default_criteria();
    c.from = Some(d(2026, 12, 10));
    c.to = Some(d(2026, 12, 16));
    c.sort.descending = false;
    let page = f.session.search_page(&c, att_today(), 0, 3).unwrap();
    assert_eq!(page.total, 4);
    let want: Vec<_> = page.rows.iter().map(|r| r.transaction).collect();
    let got: Vec<_> = a.coming_up.iter().map(|r| r.transaction).collect();
    assert_eq!(got, want);
}

#[test]
fn coming_up_window_excludes_today_and_day_8() {
    let f = Fixture::new();
    add(&f, att_today(), "Today");
    add(&f, d(2026, 12, 17), "Day eight");
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.coming_up_total, 0);
    let day7 = add(&f, d(2026, 12, 16), "Day seven");
    let day1 = add(&f, d(2026, 12, 10), "Day one");
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.coming_up_total, 2);
    assert_eq!(
        a.coming_up
            .iter()
            .map(|r| r.transaction)
            .collect::<Vec<_>>(),
        vec![day1, day7]
    );
}

#[test]
fn coming_up_includes_voided_transactions() {
    let f = Fixture::new();
    let id = add(&f, d(2026, 12, 12), "Oops");
    f.session
        .void_transaction(Origin::Desktop, id, "oops")
        .unwrap();
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.coming_up_total, 1);
    assert!(a.coming_up[0].voided);
}

#[test]
fn feat_overview_ac8_nothing_needs_attention() {
    let f = Fixture::new();
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.missing_prices.is_empty());
    assert!(a.stale_prices.is_empty());
    assert!(a.reconciliations.is_empty());
    assert_eq!(a.coming_up_total, 0);
    assert!(a.coming_up.is_empty());
}

#[test]
fn hidden_or_negative_holding_counts_as_held() {
    let f = Fixture::new();
    let (hidden, hidden_acct) = add_security(&f, 1, "HIDD", true);
    let (short, short_acct) = add_security(&f, 2, "SHRT", false);
    hold(&f, hidden_acct, dec!(3));
    hold(&f, short_acct, dec!(-2));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert_eq!(a.missing_prices, vec![hidden, short]);
}

#[test]
fn fresh_price_is_neither_missing_nor_stale() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE", false);
    hold(&f, acct, dec!(10));
    put(&f, vwce, d(2026, 12, 8), dec!(95.2));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.missing_prices.is_empty() && a.stale_prices.is_empty());
}

#[test]
fn a_statement_in_the_past_without_pending_is_not_listed() {
    let f = Fixture::new();
    record_statement(
        &f,
        f.checking,
        Some(Statement {
            date: d(2026, 11, 1),
            ending_balance: dec!(1),
        }),
    );
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.reconciliations.is_empty());
}

#[test]
fn a_stale_price_dated_after_today_reports_its_distance() {
    let f = Fixture::new();
    let (vwce, acct) = add_security(&f, 1, "VWCE", false);
    hold(&f, acct, dec!(10));
    put(&f, vwce, d(2026, 12, 20), dec!(95.2));
    let a = f.session.overview_attention(att_today()).unwrap();
    assert!(a.missing_prices.is_empty());
    assert_eq!(a.stale_prices.len(), 1);
    assert_eq!(a.stale_prices[0].age_days, 11);
}

// --- Key figures (FEAT-OVERVIEW 2) ---

fn fig_today() -> Date {
    d(2026, 12, 9)
}

fn eur_money(f: &Fixture, amount: rust_decimal::Decimal) -> Money {
    Money::new(amount, f.eur)
}

/// A category account of `class` in `commodity`.
fn category_in(
    f: &Fixture,
    n: u128,
    name: &str,
    class: AccountClass,
    commodity: CommodityId,
) -> AccountId {
    let c = f
        .book()
        .read(|r| r.commodities())
        .unwrap()
        .into_iter()
        .find(|c| c.id() == commodity)
        .unwrap();
    let a = Account::new(
        AccountId::from_uuid(Uuid::from_u128(400 + n)),
        AccountName::parse(name).unwrap(),
        class,
        Some(AccountKind::Category),
        &c,
        None,
    )
    .unwrap();
    f.book().write(|w| w.insert_account(&a)).unwrap();
    a.id
}

fn expense(f: &Fixture, n: u128, name: &str) -> AccountId {
    category_in(f, n, name, AccountClass::Expense, f.eur)
}

/// A transaction in `currency` moving `amount` from `from` to `to`.
fn xfer(
    f: &Fixture,
    currency: CommodityId,
    day: Date,
    from: AccountId,
    to: AccountId,
    amount: rust_decimal::Decimal,
) {
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                currency,
                day,
                "x",
                &[(from, -amount, -amount), (to, amount, amount)],
            ),
        )
        .unwrap();
}

fn spend(f: &Fixture, day: Date, to: AccountId, amount: rust_decimal::Decimal) {
    xfer(f, f.eur, day, f.checking, to, amount);
}

fn earn(f: &Fixture, day: Date, amount: rust_decimal::Decimal) {
    xfer(f, f.eur, day, f.salary, f.checking, amount);
}

fn net_worth_of(f: &Fixture, today: Date) -> ocash_app::queries::overview::OverviewNetWorth {
    f.session
        .overview_net_worth(today, OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap()
}

fn month_of(today: Date) -> ReportPeriod {
    let m = YearMonth::new(today.year(), today.month()).unwrap();
    ReportPeriod::Custom { from: m, to: m }
}

#[test]
fn feat_overview_ac1_net_worth_today_and_change() {
    let f = Fixture::new();
    earn(&f, d(2026, 11, 30), dec!(2480.00));
    earn(&f, d(2026, 12, 9), dec!(420.10));
    let nw = net_worth_of(&f, fig_today());
    assert_eq!(nw.today.known, eur_money(&f, dec!(2900.10)));
    assert_eq!(nw.change.known, eur_money(&f, dec!(420.10)));
    assert_eq!(nw.points.len(), 12);
    assert_eq!(nw.points[11], nw.today);
    assert_eq!(nw.points[10].known, eur_money(&f, dec!(2480.00)));
}

#[test]
fn feat_overview_ac2_saved_and_overspent() {
    let f = Fixture::new();
    earn(&f, d(2026, 12, 1), dec!(3000.00));
    spend(&f, d(2026, 12, 5), f.groceries, dec!(2379.90));
    let m = f
        .session
        .overview_income_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    assert_eq!(m.income.known, eur_money(&f, dec!(3000.00)));
    assert_eq!(m.spending.known, eur_money(&f, dec!(2379.90)));
    assert_eq!(m.difference.known, eur_money(&f, dec!(620.10)));

    let g = Fixture::new();
    earn(&g, d(2026, 12, 1), dec!(3000.00));
    spend(&g, d(2026, 12, 5), g.groceries, dec!(3080.00));
    let m = g
        .session
        .overview_income_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    assert_eq!(m.difference.known, eur_money(&g, dec!(-80.00)));
}

fn top_book() -> Fixture {
    let f = Fixture::new();
    let housing = expense(&f, 1, "Housing");
    let transport = expense(&f, 2, "Transport");
    let clothing = expense(&f, 3, "Clothing");
    let refunds = expense(&f, 4, "Refunds");
    earn(&f, d(2026, 12, 1), dec!(5000.00));
    spend(&f, d(2026, 12, 2), housing, dec!(950.00));
    spend(&f, d(2026, 12, 3), f.groceries, dec!(412.80));
    spend(&f, d(2026, 12, 4), transport, dec!(120.00));
    spend(&f, d(2026, 12, 5), clothing, dec!(80.00));
    xfer(&f, f.eur, d(2026, 12, 6), refunds, f.checking, dec!(15.00));
    f
}

#[test]
fn feat_overview_ac3_top_three_positive_categories() {
    let f = top_book();
    let t = f
        .session
        .overview_top_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    let names: Vec<AccountId> = t.categories.iter().map(|c| c.account).collect();
    assert_eq!(
        names,
        [
            AccountId::from_uuid(Uuid::from_u128(401)),
            f.groceries,
            AccountId::from_uuid(Uuid::from_u128(402)),
        ]
    );
    assert_eq!(t.categories[0].total.known, eur_money(&f, dec!(950.00)));
    // The tile's total is the whole month's spending (plan decision 3).
    assert_eq!(t.total.known, eur_money(&f, dec!(1547.80)));
}

/// An Expense category of `n` under `parent`.
fn expense_under(f: &Fixture, n: u128, name: &str, parent: AccountId) -> AccountId {
    let id = expense(f, n, name);
    reparent(f, id, parent);
    id
}

fn reparent(f: &Fixture, id: AccountId, parent: AccountId) {
    let mut a = f
        .book()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.id == id)
        .unwrap();
    a.parent = Some(parent);
    f.book().write(|w| w.update_account(&a)).unwrap();
}

/// A book whose only top-level Expense category is "Aufwendungen" (the fixture's own
/// Expense categories move below it).
fn single_root_book() -> (Fixture, AccountId) {
    let f = Fixture::new();
    let root = expense(&f, 10, "Aufwendungen");
    reparent(&f, f.groceries, root);
    reparent(&f, f.food, root);
    (f, root)
}

fn top_of(f: &Fixture) -> ocash_app::queries::overview::OverviewTopSpending {
    f.session
        .overview_top_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap()
}

fn accounts_of(t: &ocash_app::queries::overview::OverviewTopSpending) -> Vec<AccountId> {
    t.categories.iter().map(|c| c.account).collect()
}

#[test]
fn feat_overview_ac18_single_top_level_category_descends() {
    let (f, root) = single_root_book();
    let housing = expense_under(&f, 1, "Wohnung", root);
    let car = expense_under(&f, 2, "Auto", root);
    let clothing = expense_under(&f, 3, "Kleidung", root);
    earn(&f, d(2026, 12, 1), dec!(5000.00));
    spend(&f, d(2026, 12, 2), housing, dec!(950.00));
    spend(&f, d(2026, 12, 3), f.groceries, dec!(412.80));
    spend(&f, d(2026, 12, 4), car, dec!(120.00));
    spend(&f, d(2026, 12, 5), clothing, dec!(80.00));
    let t = top_of(&f);
    assert_eq!(accounts_of(&t), [housing, f.groceries, car]);
    assert_eq!(t.category, Some(root));
    assert_eq!(t.total.known, eur_money(&f, dec!(1562.80)));
}

#[test]
fn feat_overview_ac18_a_second_top_level_category_lists_the_top_level() {
    let (f, root) = single_root_book();
    let other = expense(&f, 11, "Other");
    spend(&f, d(2026, 12, 2), other, dec!(10.00));
    spend(&f, d(2026, 12, 3), f.groceries, dec!(5.00));
    let t = top_of(&f);
    assert_eq!(t.category, None);
    assert_eq!(accounts_of(&t), [other, root]);
}

#[test]
fn feat_overview_ac18_a_hidden_second_top_level_category_prevents_descent() {
    let (f, _root) = single_root_book();
    let other = expense(&f, 11, "Other");
    let mut a = f
        .book()
        .read(|r| r.accounts())
        .unwrap()
        .into_iter()
        .find(|a| a.id == other)
        .unwrap();
    a.hidden = true;
    f.book().write(|w| w.update_account(&a)).unwrap();
    spend(&f, d(2026, 12, 3), f.groceries, dec!(5.00));
    assert_eq!(top_of(&f).category, None);
}

#[test]
fn feat_overview_ac18_descends_through_nested_single_categories() {
    let f = Fixture::new();
    let root = expense(&f, 10, "Aufwendungen");
    let all = expense_under(&f, 11, "Alles", root);
    reparent(&f, f.groceries, all);
    reparent(&f, f.food, all);
    let b = expense_under(&f, 12, "B", all);
    spend(&f, d(2026, 12, 3), f.groceries, dec!(30.00));
    spend(&f, d(2026, 12, 4), b, dec!(20.00));
    let t = top_of(&f);
    assert_eq!(t.category, Some(all));
    assert_eq!(accounts_of(&t), [f.groceries, b]);
}

#[test]
fn feat_overview_ac18_a_single_category_without_sub_categories_is_listed_itself() {
    // The fixture's own Expense categories become Asset accounts, leaving one childless
    // Expense category.
    let g = Fixture::new();
    let single = expense(&g, 10, "Everything");
    for id in [g.groceries, g.food] {
        let mut a = g
            .book()
            .read(|r| r.accounts())
            .unwrap()
            .into_iter()
            .find(|a| a.id == id)
            .unwrap();
        a.class = AccountClass::Asset;
        a.kind = AccountKind::Bank;
        g.book().write(|w| w.update_account(&a)).unwrap();
    }
    earn(&g, d(2026, 12, 1), dec!(100.00));
    spend(&g, d(2026, 12, 3), single, dec!(5.00));
    let t = top_of(&g);
    assert_eq!(t.category, None);
    assert_eq!(accounts_of(&t), [single]);
}

#[test]
fn feat_overview_ac18_splits_on_the_category_count_in_the_total_but_are_not_listed() {
    let (f, root) = single_root_book();
    spend(&f, d(2026, 12, 3), f.groceries, dec!(30.00));
    spend(&f, d(2026, 12, 4), root, dec!(20.00));
    let t = top_of(&f);
    assert_eq!(t.category, Some(root));
    assert_eq!(accounts_of(&t), [f.groceries]);
    assert_eq!(t.total.known, eur_money(&f, dec!(50.00)));
}

#[test]
fn feat_overview_ac15_usd_spending_converted_at_post_dates() {
    let f = Fixture::new();
    let us_food = category_in(&f, 5, "US food", AccountClass::Expense, f.usd);
    let us_pay = category_in(&f, 6, "US pay", AccountClass::Income, f.usd);
    xfer(
        &f,
        f.usd,
        d(2026, 11, 20),
        us_pay,
        f.savings_us,
        dec!(500.00),
    );
    put(&f, f.usd, d(2026, 12, 2), dec!(0.90));
    put(&f, f.usd, d(2026, 12, 8), dec!(0.95));
    xfer(
        &f,
        f.usd,
        d(2026, 12, 2),
        f.savings_us,
        us_food,
        dec!(100.00),
    );
    xfer(
        &f,
        f.usd,
        d(2026, 12, 8),
        f.savings_us,
        us_food,
        dec!(100.00),
    );
    let m = f
        .session
        .overview_income_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    assert_eq!(m.spending.known, eur_money(&f, dec!(185.00)));
    let report = f
        .session
        .report_income_and_spending(month_of(fig_today()), fig_today())
        .unwrap()
        .unwrap();
    assert_eq!(m.spending, report.spending);
}

#[test]
fn figures_agree_with_reports() {
    let f = top_book();
    let nw = net_worth_of(&f, fig_today());
    let report = f
        .session
        .report_net_worth(ReportPeriod::LastTwelveMonths, fig_today(), SignMode::Plain)
        .unwrap()
        .unwrap();
    assert_eq!(nw.today, report.today_net);
    let wmg = f
        .session
        .report_where_the_money_goes(
            month_of(fig_today()),
            fig_today(),
            ReportSide::Spending,
            None,
        )
        .unwrap()
        .unwrap();
    let top = f
        .session
        .overview_top_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    let expected: Vec<_> = wmg
        .bars
        .iter()
        .filter(|b| matches!(b.kind, BarKind::Category { .. }))
        .take(3)
        .map(|b| (b.account.unwrap(), b.total.clone()))
        .collect();
    let actual: Vec<_> = top
        .categories
        .iter()
        .map(|c| (c.account, c.total.clone()))
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(top.total, wmg.total);
}

#[test]
fn feat_overview_ac4_net_worth_incomplete_without_price() {
    let f = Fixture::new();
    earn(&f, d(2026, 11, 30), dec!(100.00));
    let (vwce, acct) = add_security(&f, 1, "VWCE", false);
    hold(&f, acct, dec!(10));
    let nw = net_worth_of(&f, fig_today());
    assert_eq!(nw.today.status, ValuationStatus::Missing);
    assert_eq!(nw.today.unconverted, [Money::new(dec!(10), vwce)]);
    assert_eq!(nw.today.known, eur_money(&f, dec!(100.00)));
}

#[test]
fn only_starting_balances_give_zero_month() {
    let f = Fixture::new();
    earn(&f, d(2026, 10, 15), dec!(100.00));
    let m = f
        .session
        .overview_income_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    assert!(m.income.known.amount().is_zero());
    assert!(m.spending.known.amount().is_zero());
    assert!(m.difference.known.amount().is_zero());
    let t = f
        .session
        .overview_top_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    assert!(t.categories.is_empty());
}

#[test]
fn future_transactions_are_excluded() {
    let f = Fixture::new();
    earn(&f, d(2026, 12, 1), dec!(100.00));
    earn(&f, d(2026, 12, 20), dec!(900.00));
    spend(&f, d(2026, 12, 25), f.groceries, dec!(50.00));
    let nw = net_worth_of(&f, fig_today());
    assert_eq!(nw.today.known, eur_money(&f, dec!(100.00)));
    let m = f
        .session
        .overview_income_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    assert_eq!(m.income.known, eur_money(&f, dec!(100.00)));
    assert!(m.spending.known.amount().is_zero());
}

#[test]
fn change_on_the_first_of_january() {
    let f = Fixture::new();
    earn(&f, d(2026, 12, 31), dec!(1000.00));
    earn(&f, d(2027, 1, 1), dec!(70.00));
    let nw = net_worth_of(&f, d(2027, 1, 1));
    assert_eq!(nw.today.known, eur_money(&f, dec!(1070.00)));
    assert_eq!(nw.change.known, eur_money(&f, dec!(70.00)));
    let m = f
        .session
        .overview_income_spending(d(2027, 1, 1), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    assert_eq!(m.income.known, eur_money(&f, dec!(70.00)));
}

#[test]
fn empty_book_is_none() {
    let f = Fixture::new();
    assert!(
        f.session
            .overview_net_worth(fig_today(), OverviewPeriod::ThisMonth)
            .unwrap()
            .is_none()
    );
    assert!(
        f.session
            .overview_income_spending(fig_today(), OverviewPeriod::ThisMonth)
            .unwrap()
            .is_none()
    );
    assert!(
        f.session
            .overview_top_spending(fig_today(), OverviewPeriod::ThisMonth)
            .unwrap()
            .is_none()
    );
}

// --- Key figures follow the Category totals period (FEAT-OVERVIEW 1.6, AC16) ---

/// An Equity account (an outflow that is neither income nor spending).
fn equity(f: &Fixture, n: u128) -> AccountId {
    let c = f
        .book()
        .read(|r| r.commodities())
        .unwrap()
        .into_iter()
        .find(|c| c.id() == f.eur)
        .unwrap();
    let a = Account::new(
        AccountId::from_uuid(Uuid::from_u128(400 + n)),
        AccountName::parse("Equity").unwrap(),
        AccountClass::Equity,
        None,
        &c,
        None,
    )
    .unwrap();
    f.book().write(|w| w.insert_account(&a)).unwrap();
    a.id
}

/// AC16's book: EUR 2,000.00 at the end of 2025, EUR 2,900.10 on 9 Dec 2026, income
/// 36,000.00 and spending 30,500.00 in 2026 with Housing the largest category.
fn year_book() -> Fixture {
    let f = Fixture::new();
    let housing = expense(&f, 1, "Housing");
    let owner = equity(&f, 9);
    earn(&f, d(2025, 12, 31), dec!(2000.00));
    earn(&f, d(2026, 2, 1), dec!(36000.00));
    spend(&f, d(2026, 3, 1), housing, dec!(20000.00));
    spend(&f, d(2026, 4, 1), f.groceries, dec!(10500.00));
    // 5,500.00 saved, of which 4,599.90 was moved out of the book's assets.
    xfer(&f, f.eur, d(2026, 5, 1), f.checking, owner, dec!(4599.90));
    f
}

#[test]
fn feat_overview_ac16_year_figures() {
    let f = year_book();
    let year = OverviewPeriod::ThisYear;
    let nw = f
        .session
        .overview_net_worth(fig_today(), year)
        .unwrap()
        .unwrap();
    assert_eq!(nw.today.known, eur_money(&f, dec!(2900.10)));
    assert_eq!(nw.change.known, eur_money(&f, dec!(900.10)));
    // The sparkline keeps its 12 points, whatever the period.
    let month = net_worth_of(&f, fig_today());
    assert_eq!(nw.points, month.points);
    assert_eq!(nw.points.len(), 12);
    let m = f
        .session
        .overview_income_spending(fig_today(), year)
        .unwrap()
        .unwrap();
    assert_eq!(m.income.known, eur_money(&f, dec!(36000.00)));
    assert_eq!(m.spending.known, eur_money(&f, dec!(30500.00)));
    assert_eq!(m.difference.known, eur_money(&f, dec!(5500.00)));
    let t = f
        .session
        .overview_top_spending(fig_today(), year)
        .unwrap()
        .unwrap();
    assert_eq!(
        t.categories[0].account,
        AccountId::from_uuid(Uuid::from_u128(401))
    );
    assert_eq!(t.categories[0].total.known, eur_money(&f, dec!(20000.00)));
    assert_eq!(t.total.known, eur_money(&f, dec!(30500.00)));
}

#[test]
fn year_top_spending_counts_earlier_months_of_the_year() {
    let f = year_book();
    let month = f
        .session
        .overview_top_spending(fig_today(), OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    assert!(month.categories.is_empty());
    let year = f
        .session
        .overview_top_spending(fig_today(), OverviewPeriod::ThisYear)
        .unwrap()
        .unwrap();
    assert_eq!(year.categories.len(), 2);
}

#[test]
fn year_change_equals_month_change_in_january() {
    let f = Fixture::new();
    earn(&f, d(2026, 12, 31), dec!(1000.00));
    earn(&f, d(2027, 1, 3), dec!(70.00));
    let today = d(2027, 1, 5);
    let y = f
        .session
        .overview_net_worth(today, OverviewPeriod::ThisYear)
        .unwrap()
        .unwrap();
    let m = f
        .session
        .overview_net_worth(today, OverviewPeriod::ThisMonth)
        .unwrap()
        .unwrap();
    assert_eq!(y.change, m.change);
    assert_eq!(y.change.known, eur_money(&f, dec!(70.00)));
}

#[test]
fn year_change_in_december_reaches_before_the_twelve_points() {
    let f = Fixture::new();
    // The 12 points run January to December: none is 31 December of last year.
    earn(&f, d(2025, 12, 31), dec!(500.00));
    earn(&f, d(2026, 6, 1), dec!(300.00));
    let y = f
        .session
        .overview_net_worth(fig_today(), OverviewPeriod::ThisYear)
        .unwrap()
        .unwrap();
    assert_eq!(y.change.known, eur_money(&f, dec!(300.00)));
    assert_eq!(y.today.known, eur_money(&f, dec!(800.00)));
}

#[test]
fn year_figures_of_an_empty_book_are_none() {
    let f = Fixture::new();
    let y = OverviewPeriod::ThisYear;
    assert!(
        f.session
            .overview_net_worth(fig_today(), y)
            .unwrap()
            .is_none()
    );
    assert!(
        f.session
            .overview_income_spending(fig_today(), y)
            .unwrap()
            .is_none()
    );
    assert!(
        f.session
            .overview_top_spending(fig_today(), y)
            .unwrap()
            .is_none()
    );
}
