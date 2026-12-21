//! Canonical JSON for the entity states in the history (DOM-DATA-MODEL §4).

use std::collections::{BTreeMap, HashMap};

use kuducash_app::history::{BookMetaState, EntityState, EntityType};
use kuducash_domain::account::{Account, AccountName, Statement};
use kuducash_domain::book::{BookName, BookSettings, FiscalYearStart, StaleThresholds};
use kuducash_domain::ids::{AccountId, BookId, CommodityId, PriceId, SplitId, TransactionId};
use kuducash_domain::money::{Commodity, Namespace, Scale};
use kuducash_domain::price::Price;
use kuducash_domain::transaction::{ReconcileState, Split, SplitOriginal, Transaction, VoidRecord};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::csv_layout_json::CsvLayoutJson;
pub(crate) use crate::report_json::{decode_details, encode_details};
use crate::{StorageError, codec};

/// The scales the encoder needs: of commodities, and of each account's commodity.
#[derive(Debug, Default)]
pub(crate) struct Scales {
    pub commodities: HashMap<CommodityId, Scale>,
    pub accounts: HashMap<AccountId, Scale>,
}

// One struct per state, fields in schema order (DOM-DATA-MODEL §2): serde_json writes
// them in declaration order without whitespace, which makes the text canonical (§4.3).

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountJson {
    id: String,
    parent_id: Option<String>,
    name: String,
    name_key: String,
    class: String,
    kind: String,
    commodity_id: String,
    placeholder: bool,
    hidden: bool,
    code: Option<String>,
    description: Option<String>,
    notes: Option<String>,
    last_statement_date: Option<String>,
    last_statement_balance: Option<String>,
    pending_statement_date: Option<String>,
    pending_statement_balance: Option<String>,
    statement_ref: Option<String>,
    csv_layout: Option<CsvLayoutJson>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CommodityJson {
    id: String,
    namespace: String,
    symbol: String,
    symbol_key: String,
    name: String,
    scale: u8,
    isin: Option<String>,
    price_provider: Option<String>,
    provider_params: Vec<[String; 2]>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TxnJson {
    id: String,
    currency_id: String,
    post_date: String,
    entered_at: String,
    number: Option<String>,
    description: String,
    notes: Option<String>,
    void_reason: Option<String>,
    voided_at: Option<String>,
    splits: Vec<SplitJson>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SplitJson {
    id: String,
    txn_id: String,
    position: u32,
    account_id: String,
    value: String,
    amount: String,
    memo: String,
    action: Option<String>,
    reconcile_state: String,
    reconciled_on: Option<String>,
    void_value: Option<String>,
    void_amount: Option<String>,
    bank_ref: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PriceJson {
    id: String,
    commodity_id: String,
    currency_id: String,
    date: String,
    value: String,
    source: String,
    txn_id: Option<String>,
    entered_at: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsJson {
    id: u8,
    default_currency_id: String,
    fiscal_year_start: String,
    price_policy: String,
    stale_threshold_securities_days: u16,
    stale_threshold_currencies_days: u16,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MetaJson {
    id: u8,
    book_id: String,
    name: String,
    created_at: String,
    created_with: String,
}

fn scale_of_commodity(scales: &Scales, id: CommodityId) -> Result<Scale, StorageError> {
    scales
        .commodities
        .get(&id)
        .copied()
        .ok_or(StorageError::InvalidInput)
}

fn scale_of_account(scales: &Scales, id: AccountId) -> Result<Scale, StorageError> {
    scales
        .accounts
        .get(&id)
        .copied()
        .ok_or(StorageError::InvalidInput)
}

fn to_text<T: Serialize>(value: &T) -> Result<String, StorageError> {
    serde_json::to_string(value).map_err(|_| StorageError::InvalidInput)
}

fn statement(
    s: Option<&Statement>,
    scale: Scale,
) -> Result<(Option<String>, Option<String>), StorageError> {
    match s {
        None => Ok((None, None)),
        Some(s) => Ok((
            Some(codec::format_date(s.date)),
            Some(codec::format_amount_column(s.ending_balance, scale)?),
        )),
    }
}

/// The canonical JSON of one entity state. Amounts are written with the scale of their
/// commodity, taken from `scales`; a missing scale is `InvalidInput`.
pub(crate) fn encode(state: &EntityState, scales: &Scales) -> Result<String, StorageError> {
    match state {
        EntityState::Account(a) => {
            let scale = scale_of_commodity(scales, a.commodity)?;
            let (last_date, last_balance) = statement(a.last_statement.as_ref(), scale)?;
            let (pending_date, pending_balance) = statement(a.pending_statement.as_ref(), scale)?;
            to_text(&AccountJson {
                id: a.id.to_string(),
                parent_id: a.parent.map(|p| p.to_string()),
                name: a.name.as_str().to_owned(),
                name_key: a.name.key(),
                class: codec::class_to_text(a.class).to_owned(),
                kind: codec::kind_to_text(a.kind).to_owned(),
                commodity_id: a.commodity.to_string(),
                placeholder: a.placeholder,
                hidden: a.hidden,
                code: a.code.clone(),
                description: a.description.clone(),
                notes: a.notes.clone(),
                last_statement_date: last_date,
                last_statement_balance: last_balance,
                pending_statement_date: pending_date,
                pending_statement_balance: pending_balance,
                statement_ref: a.statement_ref.clone(),
                csv_layout: a.csv_layout.as_ref().map(CsvLayoutJson::from_domain),
            })
        }
        EntityState::Commodity(c) => to_text(&CommodityJson {
            id: c.id().to_string(),
            namespace: c.namespace().as_str().to_owned(),
            symbol: c.symbol().to_owned(),
            symbol_key: c.symbol_key(),
            name: c.name().to_owned(),
            scale: c.scale().get(),
            isin: c.lookup().isin.as_ref().map(|i| i.as_str().to_owned()),
            price_provider: c.lookup().provider.map(|p| p.to_string()),
            provider_params: codec::params_to_pairs(&c.lookup().params),
        }),
        EntityState::Transaction(t) => to_text(&encode_txn(t, scales)?),
        EntityState::Price(p) => to_text(&PriceJson {
            id: p.id.to_string(),
            commodity_id: p.commodity.to_string(),
            currency_id: p.currency.to_string(),
            date: codec::format_date(p.date),
            value: codec::format_price_column(p.value),
            source: codec::price_source_to_text(p.source).to_owned(),
            txn_id: p.transaction.map(|t| t.to_string()),
            entered_at: codec::format_timestamp(p.entered_at)?,
        }),
        EntityState::BookSettings(s) => to_text(&SettingsJson {
            id: 1,
            default_currency_id: s.default_currency.to_string(),
            fiscal_year_start: s.fiscal_year_start.to_string(),
            price_policy: codec::price_policy_to_text(s.price_policy).to_owned(),
            stale_threshold_securities_days: s.stale.securities_days(),
            stale_threshold_currencies_days: s.stale.currencies_days(),
        }),
        EntityState::BookMeta(m) => to_text(&MetaJson {
            id: 1,
            book_id: m.book_id.to_string(),
            name: m.name.as_str().to_owned(),
            created_at: codec::format_timestamp(m.created_at)?,
            created_with: m.created_with.clone(),
        }),
    }
}

fn encode_txn(t: &Transaction, scales: &Scales) -> Result<TxnJson, StorageError> {
    let value_scale = scale_of_commodity(scales, t.currency)?;
    let originals: HashMap<SplitId, &SplitOriginal> = t
        .void
        .iter()
        .flat_map(|v| v.originals.iter().map(|o| (o.split, o)))
        .collect();
    let mut splits = Vec::with_capacity(t.splits.len());
    for (position, s) in t.splits.iter().enumerate() {
        let amount_scale = scale_of_account(scales, s.account)?;
        let (void_value, void_amount) = match originals.get(&s.id) {
            None => (None, None),
            Some(o) => (
                Some(codec::format_amount_column(o.value, value_scale)?),
                Some(codec::format_amount_column(o.amount, amount_scale)?),
            ),
        };
        let reconciled_on = match s.reconcile {
            ReconcileState::Reconciled { on } => Some(codec::format_date(on)),
            _ => None,
        };
        splits.push(SplitJson {
            id: s.id.to_string(),
            txn_id: t.id.to_string(),
            position: u32::try_from(position).map_err(|_| StorageError::InvalidInput)?,
            account_id: s.account.to_string(),
            value: codec::format_amount_column(s.value, value_scale)?,
            amount: codec::format_amount_column(s.amount, amount_scale)?,
            memo: s.memo.clone(),
            action: s.action.clone(),
            reconcile_state: codec::reconcile_state_to_text(&s.reconcile).to_owned(),
            reconciled_on,
            void_value,
            void_amount,
            bank_ref: s.bank_ref.clone(),
        });
    }
    let (void_reason, voided_at) = match &t.void {
        None => (None, None),
        Some(v) => (
            Some(v.reason.clone()),
            Some(codec::format_timestamp(v.voided_at)?),
        ),
    };
    Ok(TxnJson {
        id: t.id.to_string(),
        currency_id: t.currency.to_string(),
        post_date: codec::format_date(t.post_date),
        entered_at: codec::format_timestamp(t.entered_at)?,
        number: t.number.clone(),
        description: t.description.clone(),
        notes: t.notes.clone(),
        void_reason,
        voided_at,
        splits,
    })
}

fn bad(column: &'static str) -> StorageError {
    StorageError::CorruptRow {
        table: "history_change",
        column,
    }
}

fn from_text<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, StorageError> {
    serde_json::from_str(text).map_err(|_| bad("state"))
}

fn id<T, E>(text: &str, parse: impl FnOnce(&str) -> Result<T, E>) -> Result<T, StorageError> {
    parse(text).map_err(|_| bad("state"))
}

fn dec(text: &str) -> Result<Decimal, StorageError> {
    Decimal::from_str_exact(text).map_err(|_| bad("state"))
}

fn day(text: &str) -> Result<jiff::civil::Date, StorageError> {
    codec::parse_date(text).ok_or_else(|| bad("state"))
}

fn instant(text: &str) -> Result<jiff::Timestamp, StorageError> {
    codec::parse_timestamp(text).ok_or_else(|| bad("state"))
}

fn read_statement(
    date: Option<String>,
    balance: Option<String>,
) -> Result<Option<Statement>, StorageError> {
    match (date, balance) {
        (None, None) => Ok(None),
        (Some(d), Some(b)) => Ok(Some(Statement {
            date: day(&d)?,
            ending_balance: dec(&b)?,
        })),
        _ => Err(bad("state")),
    }
}

/// Reads a state written by `encode`. Anything that doesn't decode is `CorruptRow`.
pub(crate) fn decode(entity: EntityType, text: &str) -> Result<EntityState, StorageError> {
    Ok(match entity {
        EntityType::Account => {
            let j: AccountJson = from_text(text)?;
            EntityState::Account(Account {
                id: id(&j.id, AccountId::parse)?,
                name: AccountName::parse(&j.name).map_err(|_| bad("state"))?,
                class: codec::class_from_text(&j.class).ok_or_else(|| bad("state"))?,
                kind: codec::kind_from_text(&j.kind).ok_or_else(|| bad("state"))?,
                commodity: id(&j.commodity_id, CommodityId::parse)?,
                parent: j.parent_id.map(|p| id(&p, AccountId::parse)).transpose()?,
                placeholder: j.placeholder,
                hidden: j.hidden,
                code: j.code,
                description: j.description,
                notes: j.notes,
                statement_ref: j.statement_ref,
                csv_layout: j
                    .csv_layout
                    .map(|l| l.into_domain("history", "state"))
                    .transpose()?,
                last_statement: read_statement(j.last_statement_date, j.last_statement_balance)?,
                pending_statement: read_statement(
                    j.pending_statement_date,
                    j.pending_statement_balance,
                )?,
            })
        }
        EntityType::Commodity => {
            let j: CommodityJson = from_text(text)?;
            let cid = id(&j.id, CommodityId::parse)?;
            let c = if j.namespace == Namespace::Currency.as_str() {
                Commodity::currency(cid, &j.symbol).map_err(|_| bad("state"))?
            } else {
                Commodity::security(cid, &j.namespace, &j.symbol, &j.name, j.scale)
                    .map_err(|_| bad("state"))?
            };
            if c.scale().get() != j.scale {
                return Err(bad("state"));
            }
            let lookup = codec::lookup_from_parts(
                j.isin.as_deref(),
                j.price_provider.as_deref(),
                j.provider_params,
            )
            .ok_or_else(|| bad("state"))?;
            EntityState::Commodity(c.with_lookup(lookup).map_err(|_| bad("state"))?)
        }
        EntityType::Transaction => EntityState::Transaction(decode_txn(from_text(text)?)?),
        EntityType::Price => {
            let j: PriceJson = from_text(text)?;
            EntityState::Price(Price {
                id: id(&j.id, PriceId::parse)?,
                commodity: id(&j.commodity_id, CommodityId::parse)?,
                currency: id(&j.currency_id, CommodityId::parse)?,
                date: day(&j.date)?,
                value: dec(&j.value)?,
                source: codec::price_source_from_text(&j.source).ok_or_else(|| bad("state"))?,
                transaction: j.txn_id.map(|t| id(&t, TransactionId::parse)).transpose()?,
                entered_at: instant(&j.entered_at)?,
            })
        }
        EntityType::BookSettings => {
            let j: SettingsJson = from_text(text)?;
            EntityState::BookSettings(BookSettings {
                default_currency: id(&j.default_currency_id, CommodityId::parse)?,
                fiscal_year_start: FiscalYearStart::parse(&j.fiscal_year_start)
                    .map_err(|_| bad("state"))?,
                price_policy: codec::price_policy_from_text(&j.price_policy)
                    .ok_or_else(|| bad("state"))?,
                stale: StaleThresholds::new(
                    j.stale_threshold_securities_days,
                    j.stale_threshold_currencies_days,
                )
                .map_err(|_| bad("state"))?,
            })
        }
        EntityType::BookMeta => {
            let j: MetaJson = from_text(text)?;
            EntityState::BookMeta(BookMetaState {
                book_id: id(&j.book_id, BookId::parse)?,
                name: BookName::parse(&j.name).map_err(|_| bad("state"))?,
                created_at: instant(&j.created_at)?,
                created_with: j.created_with,
            })
        }
    })
}

fn decode_txn(j: TxnJson) -> Result<Transaction, StorageError> {
    let mut splits = Vec::with_capacity(j.splits.len());
    let mut originals = Vec::new();
    for (position, s) in j.splits.into_iter().enumerate() {
        if usize::try_from(s.position).ok() != Some(position) {
            return Err(bad("state"));
        }
        let split_id = id(&s.id, SplitId::parse)?;
        let reconciled_on = s.reconciled_on.as_deref().map(day).transpose()?;
        splits.push(Split {
            id: split_id,
            account: id(&s.account_id, AccountId::parse)?,
            value: dec(&s.value)?,
            amount: dec(&s.amount)?,
            memo: s.memo,
            action: s.action,
            reconcile: codec::reconcile_state_from_text(&s.reconcile_state, reconciled_on)
                .ok_or_else(|| bad("state"))?,
            bank_ref: s.bank_ref,
        });
        match (s.void_value, s.void_amount) {
            (None, None) => {}
            (Some(v), Some(a)) => originals.push(SplitOriginal {
                split: split_id,
                value: dec(&v)?,
                amount: dec(&a)?,
            }),
            _ => return Err(bad("state")),
        }
    }
    let void = match (j.void_reason, j.voided_at) {
        (None, None) if originals.is_empty() => None,
        (Some(reason), Some(at)) => Some(VoidRecord {
            reason,
            voided_at: instant(&at)?,
            originals,
        }),
        _ => return Err(bad("state")),
    };
    Ok(Transaction {
        id: id(&j.id, TransactionId::parse)?,
        currency: id(&j.currency_id, CommodityId::parse)?,
        post_date: day(&j.post_date)?,
        entered_at: instant(&j.entered_at)?,
        number: j.number,
        description: j.description,
        notes: j.notes,
        splits,
        void,
    })
}

/// The summary parameters as a JSON object with sorted keys.
pub(crate) fn encode_params(params: &BTreeMap<String, String>) -> String {
    // A map of strings always serialises.
    serde_json::to_string(params).unwrap_or_else(|_| "{}".to_owned())
}

pub(crate) fn decode_params(text: &str) -> Result<BTreeMap<String, String>, StorageError> {
    serde_json::from_str(text).map_err(|_| StorageError::CorruptRow {
        table: "history_entry",
        column: "summary_params",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use kuducash_domain::account::{
        AccountClass, CsvDateFormat, CsvEncoding, CsvFileSettings, CsvLayout, CsvRole,
        CsvSeparator, DecimalSeparator,
    };
    use kuducash_domain::price::PriceSource;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    fn u(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }
    fn eur() -> Commodity {
        Commodity::currency(CommodityId::from_uuid(u(100)), "EUR").unwrap()
    }
    fn acme() -> Commodity {
        Commodity::security(
            CommodityId::from_uuid(u(101)),
            "NASDAQ",
            "ACME",
            "Acme Corp.",
            4,
        )
        .unwrap()
    }
    fn scales() -> Scales {
        let mut s = Scales::default();
        s.commodities.insert(eur().id(), Scale::new(2).unwrap());
        s.commodities.insert(acme().id(), Scale::new(4).unwrap());
        s.accounts
            .insert(AccountId::from_uuid(u(1)), Scale::new(2).unwrap());
        s.accounts
            .insert(AccountId::from_uuid(u(2)), Scale::new(2).unwrap());
        s.accounts
            .insert(AccountId::from_uuid(u(3)), Scale::new(4).unwrap());
        s
    }
    fn ts(s: &str) -> jiff::Timestamp {
        s.parse().unwrap()
    }
    fn split(n: u128, account: u128, value: rust_decimal::Decimal) -> Split {
        Split {
            id: SplitId::from_uuid(u(n)),
            account: AccountId::from_uuid(u(account)),
            value,
            amount: value,
            memo: String::new(),
            action: None,
            reconcile: ReconcileState::NotReconciled,
            bank_ref: None,
        }
    }
    fn sample_layout() -> CsvLayout {
        CsvLayout {
            settings: CsvFileSettings {
                encoding: CsvEncoding::Utf16Le,
                separator: CsvSeparator::Tab,
                skip_top: 2,
                skip_bottom: 0,
                header: false,
            },
            roles: vec![CsvRole::Date, CsvRole::MoneyIn, CsvRole::MoneyOut],
            header_texts: None,
            reverse_signs: false,
            direction_in: String::new(),
            direction_out: String::new(),
            date_format: CsvDateFormat::MdySlashShort,
            decimal: DecimalSeparator::Point,
        }
    }

    fn rewe() -> Transaction {
        Transaction {
            id: TransactionId::from_uuid(u(7)),
            currency: eur().id(),
            post_date: date(2026, 3, 1),
            entered_at: ts("2026-03-01T08:00:00Z"),
            number: None,
            description: "REWE".into(),
            notes: None,
            splits: vec![split(11, 1, dec!(42.5)), split(12, 2, dec!(-42.5))],
            void: None,
        }
    }

    #[test]
    fn transaction_state_is_canonical_json() {
        let json = encode(&EntityState::Transaction(rewe()), &scales()).unwrap();
        let expected = concat!(
            r#"{"id":"00000000-0000-0000-0000-000000000007","#,
            r#""currency_id":"00000000-0000-0000-0000-000000000064","#,
            r#""post_date":"2026-03-01","entered_at":"2026-03-01T08:00:00.000Z","#,
            r#""number":null,"description":"REWE","notes":null,"void_reason":null,"voided_at":null,"#,
            r#""splits":[{"id":"00000000-0000-0000-0000-00000000000b","#,
            r#""txn_id":"00000000-0000-0000-0000-000000000007","position":0,"#,
            r#""account_id":"00000000-0000-0000-0000-000000000001","value":"42.50","amount":"42.50","#,
            r#""memo":"","action":null,"reconcile_state":"not_reconciled","reconciled_on":null,"#,
            r#""void_value":null,"void_amount":null,"bank_ref":null},"#,
            r#"{"id":"00000000-0000-0000-0000-00000000000c","#,
            r#""txn_id":"00000000-0000-0000-0000-000000000007","position":1,"#,
            r#""account_id":"00000000-0000-0000-0000-000000000002","value":"-42.50","amount":"-42.50","#,
            r#""memo":"","action":null,"reconcile_state":"not_reconciled","reconciled_on":null,"#,
            r#""void_value":null,"void_amount":null,"bank_ref":null}]}"#,
        );
        assert_eq!(json, expected);
    }

    #[test]
    fn commodity_state_json_has_lookup() {
        use kuducash_domain::ids::PriceProviderId;
        use kuducash_domain::price_provider::{Isin, PriceLookup, ProviderParams};
        let fund = acme()
            .with_lookup(PriceLookup {
                isin: Some(Isin::parse("IE00BK5BQT80").unwrap()),
                provider: Some(PriceProviderId::from_uuid(u(77))),
                params: ProviderParams::new(vec![
                    ("zone".into(), "eu".into()),
                    ("alpha".into(), "1".into()),
                ])
                .unwrap(),
            })
            .unwrap();
        let json = encode(&EntityState::Commodity(fund.clone()), &scales()).unwrap();
        assert!(json.contains(r#""isin":"IE00BK5BQT80""#), "{json}");
        assert!(
            json.ends_with(r#""provider_params":[["zone","eu"],["alpha","1"]]}"#),
            "{json}"
        );
        assert_eq!(
            decode(EntityType::Commodity, &json).unwrap(),
            EntityState::Commodity(fund)
        );
        let plain = encode(&EntityState::Commodity(acme()), &scales()).unwrap();
        assert!(plain.ends_with(r#""isin":null,"price_provider":null,"provider_params":[]}"#));
    }

    fn all_states() -> Vec<EntityState> {
        let mut checking = Account::new(
            AccountId::from_uuid(u(1)),
            AccountName::parse("Checking").unwrap(),
            AccountClass::Asset,
            None,
            &eur(),
            None,
        )
        .unwrap();
        checking.code = Some("1000".into());
        checking.notes = Some("main".into());
        checking.hidden = true;
        checking.statement_ref = Some("DE89370400440532013000".into());
        checking.csv_layout = Some(sample_layout());
        checking.last_statement = Some(Statement {
            date: date(2026, 2, 28),
            ending_balance: dec!(10.5),
        });
        let mut voided = rewe();
        voided.splits[0].reconcile = ReconcileState::Reconciled {
            on: date(2026, 3, 31),
        };
        voided.void = Some(VoidRecord {
            reason: "twice".into(),
            voided_at: ts("2026-04-01T10:00:00Z"),
            originals: vec![
                SplitOriginal {
                    split: SplitId::from_uuid(u(11)),
                    value: dec!(42.50),
                    amount: dec!(42.50),
                },
                SplitOriginal {
                    split: SplitId::from_uuid(u(12)),
                    value: dec!(-42.50),
                    amount: dec!(-42.50),
                },
            ],
        });
        for s in &mut voided.splits {
            s.value = dec!(0.00);
            s.amount = dec!(0.00);
        }
        let price = Price {
            id: PriceId::from_uuid(u(20)),
            commodity: acme().id(),
            currency: eur().id(),
            date: date(2026, 3, 1),
            value: dec!(33.33333333333333),
            source: PriceSource::Transaction,
            transaction: Some(TransactionId::from_uuid(u(7))),
            entered_at: ts("2026-03-01T08:00:00Z"),
        };
        let mut settings = BookSettings::new(eur().id());
        settings.fiscal_year_start = FiscalYearStart::parse("04-01").unwrap();
        vec![
            EntityState::Account(checking),
            EntityState::Commodity(eur()),
            EntityState::Commodity(acme()),
            EntityState::Transaction(rewe()),
            EntityState::Transaction({
                let mut with_ref = rewe();
                with_ref.splits[0].bank_ref = Some("FITID-0042".into());
                with_ref
            }),
            EntityState::Transaction(voided),
            EntityState::Price(price),
            EntityState::BookSettings(settings),
            EntityState::BookMeta(BookMetaState {
                book_id: BookId::from_uuid(u(99)),
                name: BookName::parse("Household").unwrap(),
                created_at: ts("2026-01-01T09:00:00Z"),
                created_with: "0.1.0".into(),
            }),
        ]
    }

    #[test]
    fn every_entity_type_round_trips() {
        for state in all_states() {
            let json = encode(&state, &scales()).unwrap();
            assert!(!json.contains(' ') || json.contains("Acme Corp."), "{json}");
            let back = decode(state.entity_ref().entity_type(), &json).unwrap();
            assert_eq!(back, state, "{json}");
            assert_eq!(encode(&back, &scales()).unwrap(), json);
        }
    }

    #[test]
    fn keys_follow_the_schema_order() {
        let json = encode(&all_states()[0], &scales()).unwrap();
        assert!(json.starts_with(r#"{"id":"#));
        assert!(json.contains(r#""name":"Checking","name_key":"checking","class":"asset""#));
        assert!(json.contains(r#""placeholder":false,"hidden":true"#));
        assert!(
            json.contains(r#""last_statement_date":"2026-02-28","last_statement_balance":"10.50""#)
        );
        let settings = encode(&all_states()[7], &scales()).unwrap();
        assert!(settings.starts_with(r#"{"id":1,"default_currency_id":"#));
    }

    #[test]
    fn a_missing_scale_is_refused() {
        let err = encode(&EntityState::Transaction(rewe()), &Scales::default()).unwrap_err();
        assert_eq!(err.code(), "storage.invalid_input");
    }

    #[test]
    fn a_damaged_state_is_reported_not_panicked() {
        let err = decode(EntityType::Account, r#"{"id":"x"}"#).unwrap_err();
        assert_eq!(err.code(), "storage.corrupt_row");
    }

    #[test]
    fn params_are_a_sorted_json_object() {
        let mut p = BTreeMap::new();
        p.insert("z".to_owned(), "1".to_owned());
        p.insert("a".to_owned(), "Café \"x\"".to_owned());
        let text = encode_params(&p);
        assert_eq!(text, r#"{"a":"Café \"x\"","z":"1"}"#);
        assert_eq!(decode_params(&text).unwrap(), p);
    }
}
