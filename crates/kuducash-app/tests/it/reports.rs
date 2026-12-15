//! FEAT-REPORTS-BASIC: the report queries in the core. The helpers at the top are shared
//! by the tests of every report.
use crate::common;

use common::*;
use jiff::civil::Date;
use kuducash_app::Origin;
use kuducash_app::queries::report::{
    BalanceRow, BarKind, FlowBucket, IncomeSpendingReport, NetWorthPoint, NetWorthReport,
    ReportSide, SpendingOverTimeReport, WhereMoneyGoesReport,
};
use kuducash_app::queries::search::{SearchCriteria, SearchSort, SearchSortKey};
use kuducash_app::queries::search_total::SearchTotal;
use kuducash_app::queries::sidebar::SignMode;
use kuducash_app::session::{AccountDraft, CommodityChoice, PriceDraft, SecurityDraft};
use kuducash_domain::account::{AccountClass, AccountKind, AccountName};
use kuducash_domain::book::PricePolicy;
use kuducash_domain::ids::{AccountId, CommodityId};
use kuducash_domain::money::Money;
use kuducash_domain::price::{PriceSource, ValuationStatus};
use kuducash_domain::report::{ReportPeriod, YearMonth};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn new_account(
    f: &Fixture,
    name: &str,
    class: AccountClass,
    kind: AccountKind,
    commodity: CommodityId,
    parent: Option<AccountId>,
    hidden: bool,
) -> AccountId {
    f.session
        .create_account(
            Origin::Desktop,
            AccountDraft {
                name: AccountName::parse(name).unwrap(),
                class,
                kind: Some(kind),
                commodity: CommodityChoice::Existing(commodity),
                parent,
                placeholder: false,
                hidden,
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

fn card(f: &Fixture) -> AccountId {
    new_account(
        f,
        "Credit card",
        AccountClass::Liability,
        AccountKind::CreditCard,
        f.eur,
        None,
        false,
    )
}

/// A transaction in `currency` moving `amount` from `from` to `to`.
fn transfer(
    f: &Fixture,
    currency: CommodityId,
    day: Date,
    from: AccountId,
    to: AccountId,
    amount: Decimal,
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

fn eur_transfer(f: &Fixture, day: Date, from: AccountId, to: AccountId, amount: Decimal) {
    transfer(f, f.eur, day, from, to, amount);
}

fn rate(f: &Fixture, commodity: CommodityId, date: Date, value: Decimal) {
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

fn security(f: &Fixture, symbol: &str) -> (CommodityId, AccountId) {
    let c = f
        .session
        .create_security(
            Origin::Desktop,
            SecurityDraft {
                namespace: "XETRA".into(),
                symbol: symbol.into(),
                name: symbol.into(),
                scale: 4,
            },
        )
        .unwrap()
        .value;
    let account = new_account(
        f,
        symbol,
        AccountClass::Asset,
        AccountKind::Investment,
        c.id(),
        None,
        false,
    );
    (c.id(), account)
}

fn eur(f: &Fixture, amount: Decimal) -> Money {
    Money::new(amount, f.eur)
}

fn net_worth(f: &Fixture, period: ReportPeriod, today: Date) -> NetWorthReport {
    f.session
        .report_net_worth(period, today, SignMode::Plain)
        .unwrap()
        .unwrap()
}

fn point(r: &NetWorthReport, year: i16, month: i8) -> &NetWorthPoint {
    r.points
        .iter()
        .find(|p| p.bucket.first.year() == year && p.bucket.first.month() == month)
        .unwrap()
}

fn row(r: &NetWorthReport, account: AccountId) -> &BalanceRow {
    r.balance_sheet
        .iter()
        .find(|b| b.account == account)
        .unwrap()
}

/// Checking 3,000.00 and card -500.00 on 30 Nov; 3,200.00 and -300.00 on 9 Dec.
fn ac1_book() -> (Fixture, AccountId) {
    let f = Fixture::new();
    let card = card(&f);
    eur_transfer(&f, d(2026, 11, 30), f.salary, f.checking, dec!(3000.00));
    eur_transfer(&f, d(2026, 11, 30), card, f.groceries, dec!(500.00));
    eur_transfer(&f, d(2026, 12, 9), f.salary, f.checking, dec!(200.00));
    eur_transfer(&f, d(2026, 12, 9), f.groceries, card, dec!(200.00));
    (f, card)
}

const TODAY: fn() -> Date = || d(2026, 12, 9);

#[test]
fn feat_reports_basic_ac1_points_and_headline() {
    let (f, _) = ac1_book();
    let r = net_worth(&f, ReportPeriod::LastTwelveMonths, TODAY());
    let nov = point(&r, 2026, 11);
    assert_eq!(nov.own.known, eur(&f, dec!(3000.00)));
    assert_eq!(nov.owe.known, eur(&f, dec!(-500.00)));
    assert_eq!(nov.net.known, eur(&f, dec!(2500.00)));
    let dec_ = point(&r, 2026, 12);
    assert!(dec_.bucket.so_far);
    assert_eq!(dec_.own.known, eur(&f, dec!(3200.00)));
    assert_eq!(dec_.owe.known, eur(&f, dec!(-300.00)));
    assert_eq!(dec_.net.known, eur(&f, dec!(2900.00)));
    assert_eq!(dec_.net.status, ValuationStatus::Exact);
    assert_eq!(r.today_net.known, eur(&f, dec!(2900.00)));
    assert!(!r.empty_period);
    assert!(r.missing.is_empty());
}

#[test]
fn feat_reports_basic_ac2_missing_vwce_jan_to_mar() {
    let f = Fixture::new();
    let (vwce, holding) = security(&f, "VWCE");
    // 10.0000 VWCE bought in January; a zero value keeps the book from deriving a price.
    f.session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 1, 15),
                "Buy",
                &[
                    (holding, dec!(0.00), dec!(10.0000)),
                    (f.checking, dec!(0.00), dec!(0.00)),
                ],
            ),
        )
        .unwrap();
    // Without "latest on or before" the April price would also value January.
    let mut settings = f.book().read(|r| r.settings()).unwrap();
    settings.price_policy = PricePolicy::LatestOnOrBefore;
    f.session
        .update_settings(Origin::Desktop, settings)
        .unwrap();
    rate(&f, vwce, d(2026, 4, 28), dec!(100.00));
    let r = net_worth(&f, ReportPeriod::ThisYear, d(2026, 6, 15));
    for m in 1..=3 {
        let p = point(&r, 2026, m);
        assert_eq!(p.net.status, ValuationStatus::Missing, "month {m}");
        assert_eq!(p.net.unconverted, [Money::new(dec!(10.0000), vwce)]);
        assert!(p.net.known.amount().is_zero());
    }
    let apr = point(&r, 2026, 4);
    assert_eq!(apr.net.status, ValuationStatus::Converted);
    assert_eq!(apr.net.known, eur(&f, dec!(1000.00)));
    assert_eq!(r.missing.len(), 1);
    assert_eq!(r.missing[0].commodity, vwce);
    assert_eq!(r.missing[0].ranges, [(0, 2)]);
}

#[test]
fn feat_reports_basic_ac3_usd_at_month_end() {
    let f = Fixture::new();
    let us_pay = new_account(
        &f,
        "US pay",
        AccountClass::Income,
        AccountKind::Category,
        f.usd,
        None,
        false,
    );
    transfer(
        &f,
        f.usd,
        d(2026, 10, 5),
        us_pay,
        f.savings_us,
        dec!(1000.00),
    );
    rate(&f, f.usd, d(2026, 10, 31), dec!(0.90));
    rate(&f, f.usd, d(2026, 11, 30), dec!(0.92));
    let r = net_worth(&f, ReportPeriod::LastTwelveMonths, d(2026, 12, 11));
    assert_eq!(point(&r, 2026, 10).net.known, eur(&f, dec!(900.00)));
    assert_eq!(point(&r, 2026, 11).net.known, eur(&f, dec!(920.00)));
}

#[test]
fn feat_reports_basic_ac12_future_transaction_excluded() {
    let (f, _) = ac1_book();
    eur_transfer(&f, d(2026, 12, 15), f.salary, f.checking, dec!(100.00));
    let r = net_worth(&f, ReportPeriod::LastTwelveMonths, TODAY());
    assert_eq!(point(&r, 2026, 12).net.known, eur(&f, dec!(2900.00)));
    assert_eq!(r.today_net.known, eur(&f, dec!(2900.00)));
}

#[test]
fn hidden_accounts_count_in_net_worth() {
    let f = Fixture::new();
    let vault = new_account(
        &f,
        "Vault",
        AccountClass::Asset,
        AccountKind::Cash,
        f.eur,
        None,
        true,
    );
    eur_transfer(&f, d(2026, 12, 1), f.salary, vault, dec!(100.00));
    let r = net_worth(&f, ReportPeriod::ThisYear, TODAY());
    assert_eq!(r.today_net.known, eur(&f, dec!(100.00)));
    assert_eq!(row(&r, vault).value.known, eur(&f, dec!(100.00)));
}

#[test]
fn starting_balances_only_is_not_empty() {
    let f = Fixture::new();
    f.session
        .set_starting_balance(
            Origin::Desktop,
            f.checking,
            None,
            dec!(1250.00),
            d(2026, 11, 1),
            kuducash_app::session::StartingBalanceLabels {
                account_name: "Starting balances".into(),
                description: "Starting balance".into(),
            },
        )
        .unwrap();
    let r = net_worth(&f, ReportPeriod::ThisYear, TODAY());
    assert!(!r.empty_period);
    assert_eq!(r.today_net.known, eur(&f, dec!(1250.00)));
}

#[test]
fn an_empty_book_has_no_report() {
    let f = Fixture::new();
    let r = f
        .session
        .report_net_worth(ReportPeriod::ThisYear, TODAY(), SignMode::Plain)
        .unwrap();
    assert!(r.is_none());
}

#[test]
fn future_only_book_is_empty_in_period() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 12, 15), f.salary, f.checking, dec!(100.00));
    let r = net_worth(&f, ReportPeriod::ThisYear, TODAY());
    assert!(r.empty_period);
    assert!(r.today_net.known.amount().is_zero());
}

#[test]
fn balance_sheet_has_group_totals_on_last_day() {
    let f = Fixture::new();
    let card = card(&f);
    let bank = new_account(
        &f,
        "Bank",
        AccountClass::Asset,
        AccountKind::Bank,
        f.eur,
        None,
        false,
    );
    let sub = |name| {
        new_account(
            &f,
            name,
            AccountClass::Asset,
            AccountKind::Bank,
            f.eur,
            Some(bank),
            false,
        )
    };
    let (one, two) = (sub("One"), sub("Two"));
    // Last year: the period of the report; the 2026 transactions come after its last day.
    eur_transfer(&f, d(2025, 12, 20), f.salary, one, dec!(100.00));
    eur_transfer(&f, d(2025, 12, 21), f.salary, two, dec!(50.00));
    eur_transfer(&f, d(2025, 12, 22), card, f.groceries, dec!(30.00));
    eur_transfer(&f, d(2026, 2, 1), f.salary, one, dec!(900.00));
    let r = net_worth(&f, ReportPeriod::LastYear, d(2026, 12, 11));
    assert_eq!(row(&r, bank).value.known, eur(&f, dec!(150.00)));
    assert_eq!((row(&r, bank).depth, row(&r, one).depth), (0, 1));
    assert_eq!(row(&r, one).value.known, eur(&f, dec!(100.00)));
    assert_eq!(row(&r, two).value.known, eur(&f, dec!(50.00)));
    // Liabilities stay negative in plain mode.
    assert_eq!(row(&r, card).value.known, eur(&f, dec!(-30.00)));
    // Tree order: the parent, then its children, and Assets before Liabilities.
    let order: Vec<_> = r.balance_sheet.iter().map(|b| b.account).collect();
    let at = |a| order.iter().position(|x| *x == a).unwrap();
    assert!(at(bank) < at(one) && at(one) < at(two) && at(two) < at(card));
    assert!(order.iter().all(|a| *a != f.groceries && *a != f.salary));
    // The Dec 2025 point agrees with the sheet.
    let last = r.points.last().unwrap();
    assert_eq!(last.net.known, eur(&f, dec!(120.00)));
}

#[test]
fn change_since_period_start() {
    let (f, _) = ac1_book();
    eur_transfer(&f, d(2026, 2, 10), f.salary, f.checking, dec!(1000.00));
    let nov_dec = ReportPeriod::Custom {
        from: YearMonth::new(2026, 11).unwrap(),
        to: YearMonth::new(2026, 12).unwrap(),
    };
    // 2,900.00 on 9 Dec less 1,000.00 on 31 Oct.
    let r = net_worth(&f, nov_dec, TODAY());
    assert_eq!(r.change.known, eur(&f, dec!(2900.00)));
    assert_eq!(r.today_net.known, eur(&f, dec!(3900.00)));
    // From the start of the book, the change is the whole net worth.
    let r = net_worth(&f, ReportPeriod::ThisYear, TODAY());
    assert_eq!(r.change.known, eur(&f, dec!(3900.00)));
}

fn income_spending(f: &Fixture, period: ReportPeriod, today: Date) -> IncomeSpendingReport {
    f.session
        .report_income_and_spending(period, today)
        .unwrap()
        .unwrap()
}

fn nov(r: &IncomeSpendingReport) -> &FlowBucket {
    r.buckets
        .iter()
        .find(|b| b.bucket.first == d(2026, 11, 1))
        .unwrap()
}

/// November: salary 3,000.00, groceries 400.00, rent 950.00, a 20.00 refund on
/// Groceries and a 500.00 transfer to savings.
fn ac4_book() -> Fixture {
    let f = Fixture::new();
    let rent = new_account(
        &f,
        "Rent",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        None,
        false,
    );
    let savings = new_account(
        &f,
        "Savings",
        AccountClass::Asset,
        AccountKind::Bank,
        f.eur,
        None,
        false,
    );
    eur_transfer(&f, d(2026, 11, 1), f.salary, f.checking, dec!(3000.00));
    eur_transfer(&f, d(2026, 11, 5), f.checking, f.groceries, dec!(400.00));
    eur_transfer(&f, d(2026, 11, 6), f.checking, rent, dec!(950.00));
    eur_transfer(&f, d(2026, 11, 20), f.groceries, f.checking, dec!(20.00));
    eur_transfer(&f, d(2026, 11, 21), f.checking, savings, dec!(500.00));
    f
}

#[test]
fn feat_reports_basic_ac4_nov_income_spending() {
    let f = ac4_book();
    let r = income_spending(&f, ReportPeriod::LastTwelveMonths, d(2026, 12, 9));
    let b = nov(&r);
    assert_eq!(b.income.known, eur(&f, dec!(3000.00)));
    assert_eq!(b.spending.known, eur(&f, dec!(1330.00)));
    assert_eq!(b.difference.known, eur(&f, dec!(1670.00)));
    assert_eq!(r.income.known, eur(&f, dec!(3000.00)));
    assert_eq!(r.spending.known, eur(&f, dec!(1330.00)));
    assert_eq!(r.difference.known, eur(&f, dec!(1670.00)));
    assert!(!r.empty_period);
}

#[test]
fn feat_reports_basic_ac5_matches_search_total() {
    let f = ac4_book();
    let r = income_spending(&f, ReportPeriod::LastTwelveMonths, d(2026, 12, 9));
    let criteria = SearchCriteria {
        terms: Vec::new(),
        close_matches: false,
        from: Some(d(2026, 11, 1)),
        to: Some(d(2026, 11, 30)),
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
    };
    match f.session.search_total(&criteria, d(2026, 12, 9)).unwrap() {
        SearchTotal::Flows { spent, received } => {
            assert_eq!(spent.known, eur(&f, dec!(1330.00)));
            assert_eq!(received.known, eur(&f, dec!(3000.00)));
            assert_eq!(spent.known, nov(&r).spending.known);
            assert_eq!(received.known, nov(&r).income.known);
        }
        SearchTotal::Account { .. } => panic!("expected flows"),
    }
}

#[test]
fn feat_reports_basic_ac6_difference_negative() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 11, 1), f.salary, f.checking, dec!(1000.00));
    eur_transfer(&f, d(2026, 11, 5), f.checking, f.groceries, dec!(2020.00));
    let r = income_spending(&f, ReportPeriod::LastTwelveMonths, d(2026, 12, 9));
    assert_eq!(nov(&r).difference.known, eur(&f, dec!(-1020.00)));
    assert_eq!(r.difference.known, eur(&f, dec!(-1020.00)));
}

#[test]
fn equity_splits_count_in_neither() {
    let f = Fixture::new();
    let opening = new_account(
        &f,
        "Opening",
        AccountClass::Equity,
        AccountKind::OpeningBalance,
        f.eur,
        None,
        false,
    );
    eur_transfer(&f, d(2026, 11, 1), opening, f.checking, dec!(800.00));
    let r = income_spending(&f, ReportPeriod::LastTwelveMonths, d(2026, 12, 9));
    assert!(r.income.known.amount().is_zero());
    assert!(r.spending.known.amount().is_zero());
    assert!(!r.empty_period);
}

#[test]
fn voided_counts_as_zero() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 11, 1), f.salary, f.checking, dec!(100.00));
    let v = f
        .session
        .create_transaction(
            Origin::Desktop,
            draft(
                f.eur,
                d(2026, 11, 5),
                "x",
                &[
                    (f.checking, dec!(-99.00), dec!(-99.00)),
                    (f.groceries, dec!(99.00), dec!(99.00)),
                ],
            ),
        )
        .unwrap();
    f.session
        .void_transaction(Origin::Desktop, v.value.id, "oops")
        .unwrap();
    let r = income_spending(&f, ReportPeriod::LastTwelveMonths, d(2026, 12, 9));
    assert!(r.spending.known.amount().is_zero());
    assert_eq!(r.income.known, eur(&f, dec!(100.00)));
}

#[test]
fn income_statement_parent_includes_children() {
    let f = Fixture::new();
    let fruit = new_account(
        &f,
        "Fruit",
        AccountClass::Expense,
        AccountKind::Category,
        f.eur,
        Some(f.groceries),
        false,
    );
    eur_transfer(&f, d(2026, 11, 1), f.salary, f.checking, dec!(1000.00));
    eur_transfer(&f, d(2026, 11, 5), f.checking, f.groceries, dec!(40.00));
    eur_transfer(&f, d(2026, 11, 6), f.checking, fruit, dec!(10.00));
    let r = income_spending(&f, ReportPeriod::LastTwelveMonths, d(2026, 12, 9));
    let total = |a: AccountId| r.income_statement.iter().find(|c| c.account == a).unwrap();
    assert_eq!(total(f.groceries).total.known, eur(&f, dec!(50.00)));
    assert_eq!(total(f.groceries).depth, 0);
    assert_eq!(total(fruit).total.known, eur(&f, dec!(10.00)));
    assert_eq!(total(fruit).depth, 1);
    assert_eq!(total(f.salary).total.known, eur(&f, dec!(1000.00)));
    // The Income tree comes first.
    assert_eq!(r.income_statement[0].account, f.salary);
}

fn where_money_goes(
    f: &Fixture,
    side: ReportSide,
    category: Option<AccountId>,
) -> WhereMoneyGoesReport {
    f.session
        .report_where_the_money_goes(
            ReportPeriod::LastTwelveMonths,
            d(2026, 12, 9),
            side,
            category,
        )
        .unwrap()
        .unwrap()
}

fn category(f: &Fixture, name: &str, class: AccountClass, parent: Option<AccountId>) -> AccountId {
    new_account(f, name, class, AccountKind::Category, f.eur, parent, false)
}

#[test]
fn feat_reports_basic_ac7_ten_bars_and_other() {
    let f = Fixture::new();
    for n in 1..=14 {
        let c = category(&f, &format!("Cat {n:02}"), AccountClass::Expense, None);
        eur_transfer(&f, d(2026, 11, 5), f.checking, c, Decimal::from(n * 10));
    }
    let r = where_money_goes(&f, ReportSide::Spending, None);
    assert_eq!(r.bars.len(), 11);
    assert!(r.bars[..10].iter().all(|b| matches!(
        b.kind,
        BarKind::Category {
            has_children: false
        }
    )));
    assert_eq!(r.bars[0].total.known, eur(&f, dec!(140)));
    assert_eq!(r.bars[9].total.known, eur(&f, dec!(50)));
    let other = &r.bars[10];
    assert_eq!(other.kind, BarKind::Other { count: 4 });
    assert_eq!(other.account, None);
    assert_eq!(other.total.known, eur(&f, dec!(100)));
    // The 14 categories plus the fixture's empty Groceries and Food.
    assert_eq!(r.rows.len(), 16);
    assert!(r.bars.iter().all(|b| b.share.is_some()));
    assert_eq!(r.total.known, eur(&f, dec!(1050)));
}

#[test]
fn feat_reports_basic_ac8_food_drill_down() {
    let f = Fixture::new();
    // The fixture's Food is a placeholder and takes no splits, so use a postable one.
    let food = category(&f, "Eating", AccountClass::Expense, None);
    let super_ = category(&f, "Supermarket", AccountClass::Expense, Some(food));
    let rest = category(&f, "Restaurants", AccountClass::Expense, Some(food));
    eur_transfer(&f, d(2026, 11, 5), f.checking, super_, dec!(300.00));
    eur_transfer(&f, d(2026, 11, 6), f.checking, rest, dec!(150.00));
    eur_transfer(&f, d(2026, 11, 7), f.checking, food, dec!(50.00));
    let top = where_money_goes(&f, ReportSide::Spending, None);
    let bar = top.bars.iter().find(|b| b.account == Some(food)).unwrap();
    assert_eq!(bar.total.known, eur(&f, dec!(500.00)));
    assert_eq!(bar.kind, BarKind::Category { has_children: true });
    let r = where_money_goes(&f, ReportSide::Spending, Some(food));
    assert_eq!(r.path, [food]);
    let kinds: Vec<_> = r.bars.iter().map(|b| (b.kind, b.account)).collect();
    assert_eq!(
        kinds,
        [
            (
                BarKind::Category {
                    has_children: false
                },
                Some(super_)
            ),
            (
                BarKind::Category {
                    has_children: false
                },
                Some(rest)
            ),
            (BarKind::Directly, Some(food)),
        ]
    );
    assert_eq!(r.bars[2].total.known, eur(&f, dec!(50.00)));
    assert_eq!(r.total.known, eur(&f, dec!(500.00)));
    assert!(r.rows.iter().any(|row| row.directly));
}

#[test]
fn feat_reports_basic_ac9_negative_category_in_rows_only() {
    let f = Fixture::new();
    let other = category(&f, "Gifts", AccountClass::Expense, None);
    eur_transfer(&f, d(2026, 11, 5), f.checking, f.groceries, dec!(100.00));
    eur_transfer(&f, d(2026, 11, 6), other, f.checking, dec!(30.00));
    let r = where_money_goes(&f, ReportSide::Spending, None);
    assert_eq!(r.bars.len(), 1);
    assert_eq!(r.bars[0].account, Some(f.groceries));
    let row = r.rows.iter().find(|x| x.account == other).unwrap();
    assert_eq!(row.total.known, eur(&f, dec!(-30.00)));
    // Shares are of the net total, 70.00: Groceries is 143 %.
    assert_eq!(r.total.known, eur(&f, dec!(70.00)));
    assert!(row.share.is_some());
}

#[test]
fn income_side_negates() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 11, 1), f.salary, f.checking, dec!(3000.00));
    let r = where_money_goes(&f, ReportSide::Income, None);
    assert_eq!(r.bars.len(), 1);
    assert_eq!(r.bars[0].account, Some(f.salary));
    assert_eq!(r.bars[0].total.known, eur(&f, dec!(3000.00)));
}

#[test]
fn wrong_class_category_is_refused() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 11, 1), f.salary, f.checking, dec!(3000.00));
    let ask = |side, c| {
        f.session.report_where_the_money_goes(
            ReportPeriod::LastTwelveMonths,
            d(2026, 12, 9),
            side,
            c,
        )
    };
    for (side, c) in [
        (ReportSide::Spending, Some(f.salary)),
        (ReportSide::Income, Some(f.groceries)),
        (ReportSide::Spending, Some(f.checking)),
        (
            ReportSide::Spending,
            Some(AccountId::from_uuid(uuid::Uuid::from_u128(999))),
        ),
    ] {
        let e = ask(side, c).unwrap_err();
        assert_eq!(e.code(), "report.category");
    }
}

fn spending_over_time(f: &Fixture, period: ReportPeriod) -> SpendingOverTimeReport {
    f.session
        .report_spending_over_time(period, d(2026, 12, 9))
        .unwrap()
        .unwrap()
}

/// The bucket of `year`-`month`'s index in the report's columns.
fn column(r: &SpendingOverTimeReport, year: i16, month: i8) -> usize {
    r.period
        .buckets
        .iter()
        .position(|b| b.first.year() == year && b.first.month() == month)
        .unwrap()
}

#[test]
fn feat_reports_basic_ac10_seven_coloured_two_in_other() {
    let f = Fixture::new();
    // Nine categories (Groceries is the ninth); the fixture's empty Food joins Other too.
    let spend = |c, month: i8, amount: Decimal| {
        eur_transfer(&f, d(2026, month, 5), f.checking, c, amount);
    };
    let mut cats = Vec::new();
    for (n, amount) in [
        (1, dec!(1000)),
        (2, dec!(900)),
        (3, dec!(800)),
        (4, dec!(700)),
    ] {
        let c = category(&f, &format!("A{n}"), AccountClass::Expense, None);
        spend(c, 1, amount);
        cats.push(c);
    }
    // Largest in November, fifth overall.
    let a5 = category(&f, "A5", AccountClass::Expense, None);
    spend(a5, 11, dec!(600));
    cats.push(a5);
    for (n, amount) in [(6, dec!(500)), (7, dec!(400)), (8, dec!(300))] {
        let c = category(&f, &format!("A{n}"), AccountClass::Expense, None);
        spend(c, 1, amount);
        cats.push(c);
    }
    spend(f.groceries, 1, dec!(200));
    cats.push(f.groceries);

    let r = spending_over_time(&f, ReportPeriod::LastTwelveMonths);
    assert_eq!(r.series.len(), 8);
    let colours: Vec<u8> = r.series.iter().map(|s| s.colour).collect();
    assert_eq!(colours, [1, 2, 3, 4, 5, 6, 7, 8]);
    let accounts: Vec<_> = r.series[..7].iter().map(|s| s.account).collect();
    let expected: Vec<_> = cats[..7].iter().copied().map(Some).collect();
    assert_eq!(accounts, expected);
    let other = &r.series[7];
    assert_eq!(other.account, None);
    // A8 and Groceries; the empty Food placeholder is zero everywhere and dropped (7.7).
    assert_eq!(r.folded.len(), 2);
    assert!(r.folded.iter().all(|s| s.colour == 8));
    assert_eq!(r.folded[0].account, Some(cats[7]));
    assert_eq!(r.folded[1].account, Some(f.groceries));
    assert_eq!(other.total.known, eur(&f, dec!(500)));
    assert_eq!(
        other.cells[column(&r, 2026, 1)].known,
        eur(&f, dec!(500.00))
    );
    // First in November, fifth overall: colour 5, and its November cell is its spending.
    assert_eq!(r.series[4].account, Some(a5));
    assert_eq!(
        r.series[4].cells[column(&r, 2026, 11)].known,
        eur(&f, dec!(600))
    );
    assert_eq!(r.series[4].cells.len(), r.period.buckets.len());
    assert_eq!(r.total.known, eur(&f, dec!(5400)));
    assert_eq!(r.column_totals.len(), r.period.buckets.len());
}

#[test]
fn feat_reports_basic_ac9_negative_month_keeps_real_value() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 10, 5), f.checking, f.groceries, dec!(100.00));
    eur_transfer(&f, d(2026, 11, 6), f.groceries, f.checking, dec!(30.00));
    let r = spending_over_time(&f, ReportPeriod::LastTwelveMonths);
    let row = &r.series[0];
    assert_eq!(row.account, Some(f.groceries));
    assert_eq!(row.cells[column(&r, 2026, 11)].known, eur(&f, dec!(-30.00)));
    assert_eq!(row.cells[column(&r, 2026, 10)].known, eur(&f, dec!(100.00)));
    assert_eq!(
        r.column_totals[column(&r, 2026, 11)].known,
        eur(&f, dec!(-30.00))
    );
    assert_eq!(r.total.known, eur(&f, dec!(70.00)));
}

#[test]
fn zero_month_is_not_marked_negative() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 10, 5), f.checking, f.groceries, dec!(5.00));
    eur_transfer(&f, d(2026, 11, 5), f.checking, f.groceries, dec!(20.00));
    eur_transfer(&f, d(2026, 11, 6), f.groceries, f.checking, dec!(20.00));
    let r = spending_over_time(&f, ReportPeriod::LastTwelveMonths);
    let row = r
        .series
        .iter()
        .find(|s| s.account == Some(f.groceries))
        .unwrap();
    let cell = &row.cells[column(&r, 2026, 11)];
    assert_eq!(cell.known, eur(&f, dec!(0.00)));
    assert!(!cell.known.amount().is_sign_negative());
}

#[test]
fn feat_reports_basic_ac11_all_time_yearly_cells() {
    let f = Fixture::new();
    eur_transfer(&f, d(2006, 3, 5), f.checking, f.groceries, dec!(10.00));
    eur_transfer(&f, d(2026, 3, 5), f.checking, f.groceries, dec!(20.00));
    let r = spending_over_time(&f, ReportPeriod::AllTime);
    assert_eq!(r.period.buckets.len(), 21);
    assert!(r.series.iter().all(|s| s.cells.len() == 21));
    assert!(r.folded.iter().all(|s| s.cells.len() == 21));
    assert!(r.period.buckets[20].so_far);
}

#[test]
fn bucket_boundaries_split_flows() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 10, 31), f.checking, f.groceries, dec!(10.00));
    eur_transfer(&f, d(2026, 11, 1), f.checking, f.groceries, dec!(25.00));
    let r = spending_over_time(&f, ReportPeriod::LastTwelveMonths);
    let (oct, nov) = (column(&r, 2026, 10), column(&r, 2026, 11));
    let row = &r.series[0];
    assert_eq!(row.cells[oct].known, eur(&f, dec!(10.00)));
    assert_eq!(row.cells[nov].known, eur(&f, dec!(25.00)));
    assert_eq!(r.column_totals[oct].known, eur(&f, dec!(10.00)));
    assert_eq!(r.column_totals[nov].known, eur(&f, dec!(25.00)));
    assert_eq!(r.total.known, eur(&f, dec!(35.00)));
}

#[test]
fn feat_reports_basic_ac9_other_stacks_only_positive_parts() {
    let f = Fixture::new();
    // Seven big categories fill the colours; A and B fold into Other.
    for n in 1..=7 {
        let c = category(&f, &format!("Big{n}"), AccountClass::Expense, None);
        eur_transfer(&f, d(2026, 10, 5), f.checking, c, dec!(1000));
    }
    let a = category(&f, "A", AccountClass::Expense, None);
    let b = category(&f, "B", AccountClass::Expense, None);
    eur_transfer(&f, d(2026, 11, 5), f.checking, a, dec!(50));
    eur_transfer(&f, d(2026, 11, 6), b, f.checking, dec!(30));
    eur_transfer(&f, d(2026, 10, 7), f.checking, b, dec!(20));
    let r = spending_over_time(&f, ReportPeriod::LastTwelveMonths);
    assert_eq!(r.series.len(), 8);
    let other = &r.series[7];
    let nov = column(&r, 2026, 11);
    assert_eq!(other.cells[nov].known, eur(&f, dec!(20)));
    assert_eq!(other.stack[nov].known, eur(&f, dec!(50)));
    let oct = column(&r, 2026, 10);
    assert_eq!(other.stack[oct].known, eur(&f, dec!(20)));
    // Coloured series: positive cells stack as they are.
    assert_eq!(r.series[0].stack[oct].known, eur(&f, dec!(1000)));
    assert!(
        r.series
            .iter()
            .flat_map(|s| &s.stack)
            .all(|c| !c.known.amount().is_sign_negative())
    );
}

#[test]
fn feat_reports_basic_ac9_negative_coloured_cell_stacks_zero() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 10, 5), f.checking, f.groceries, dec!(100.00));
    eur_transfer(&f, d(2026, 11, 6), f.groceries, f.checking, dec!(30.00));
    let r = spending_over_time(&f, ReportPeriod::LastTwelveMonths);
    let row = &r.series[0];
    let nov = column(&r, 2026, 11);
    assert_eq!(row.cells[nov].known, eur(&f, dec!(-30.00)));
    assert_eq!(row.stack[nov].known, eur(&f, dec!(0)));
}

#[test]
fn other_is_omitted_when_every_folded_category_is_zero() {
    let f = Fixture::new();
    eur_transfer(&f, d(2026, 10, 5), f.checking, f.groceries, dec!(100.00));
    let r = spending_over_time(&f, ReportPeriod::LastTwelveMonths);
    // The fixture's empty Food category is zero in every bucket.
    assert_eq!(r.series.len(), 1);
    assert!(r.folded.is_empty());
}
