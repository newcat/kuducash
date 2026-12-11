//! FEAT-REPORTS-BASIC: the report queries in the core. The helpers at the top are shared
//! by the tests of every report.
mod common;

use common::*;
use jiff::civil::Date;
use ocash_app::Origin;
use ocash_app::queries::report::{BalanceRow, NetWorthPoint, NetWorthReport};
use ocash_app::queries::sidebar::SignMode;
use ocash_app::session::{AccountDraft, CommodityChoice, PriceDraft, SecurityDraft};
use ocash_domain::account::{AccountClass, AccountKind, AccountName};
use ocash_domain::book::PricePolicy;
use ocash_domain::ids::{AccountId, CommodityId};
use ocash_domain::money::Money;
use ocash_domain::price::{PriceSource, ValuationStatus};
use ocash_domain::report::{ReportPeriod, YearMonth};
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
            ocash_app::session::StartingBalanceLabels {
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
