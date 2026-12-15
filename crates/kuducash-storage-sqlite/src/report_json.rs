//! The JSON of `EntryDetails` in `history_entry.details` (FEAT-IMPORT-GNUCASH 12.4): field
//! names in snake_case, enums as their stable codes, decimals and dates as text, and a
//! version tag `"v": 1` so later releases can still read what this one wrote.

use jiff::Timestamp;
use jiff::civil::Date;
use kuducash_app::history::EntryDetails;
use kuducash_app::import::{
    Adjustment, AdjustmentKind, ForeignFormat, ImportCounts, ImportReport, ItemRef, NotImportedKind,
};
use serde::{Deserialize, Serialize};

use crate::{StorageError, codec};

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DetailsJson {
    v: u32,
    import_report: ReportJson,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportJson {
    file_name: String,
    format: String,
    imported_at: Option<String>,
    counts: CountsJson,
    suggested_name: String,
    suggested_currency: Option<String>,
    adjustments: Vec<AdjustmentJson>,
    not_imported: Vec<(String, u64)>,
    split_action_as_number: bool,
    may_be_open: bool,
    balances_checked: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CountsJson {
    accounts: u64,
    categories: u64,
    transactions: u64,
    prices: u64,
    securities: u64,
    first_date: Option<String>,
    last_date: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AdjustmentJson {
    kind: String,
    item: ItemJson,
    from: Option<String>,
    to: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum ItemJson {
    Account {
        path: Vec<String>,
    },
    Transaction {
        date: Option<String>,
        description: String,
    },
    Security {
        namespace: String,
        symbol: String,
    },
    Price {
        commodity: String,
        currency: String,
        date: String,
    },
    Commodity {
        code: String,
    },
    Book,
}

fn bad() -> StorageError {
    StorageError::CorruptRow {
        table: "history_entry",
        column: "details",
    }
}

fn date_text(d: Date) -> String {
    codec::format_date(d)
}

fn date(text: &str) -> Result<Date, StorageError> {
    codec::parse_date(text).ok_or_else(bad)
}

fn item_json(item: &ItemRef) -> ItemJson {
    match item.clone() {
        ItemRef::Account { path } => ItemJson::Account { path },
        ItemRef::Transaction { date, description } => ItemJson::Transaction {
            date: date.map(date_text),
            description,
        },
        ItemRef::Security { namespace, symbol } => ItemJson::Security { namespace, symbol },
        ItemRef::Price {
            commodity,
            currency,
            date,
        } => ItemJson::Price {
            commodity,
            currency,
            date: date_text(date),
        },
        ItemRef::Commodity { code } => ItemJson::Commodity { code },
        ItemRef::Book => ItemJson::Book,
    }
}

fn item(j: ItemJson) -> Result<ItemRef, StorageError> {
    Ok(match j {
        ItemJson::Account { path } => ItemRef::Account { path },
        ItemJson::Transaction {
            date: d,
            description,
        } => ItemRef::Transaction {
            date: d.as_deref().map(date).transpose()?,
            description,
        },
        ItemJson::Security { namespace, symbol } => ItemRef::Security { namespace, symbol },
        ItemJson::Price {
            commodity,
            currency,
            date: d,
        } => ItemRef::Price {
            commodity,
            currency,
            date: date(&d)?,
        },
        ItemJson::Commodity { code } => ItemRef::Commodity { code },
        ItemJson::Book => ItemRef::Book,
    })
}

pub(crate) fn encode_details(details: &EntryDetails) -> Result<String, StorageError> {
    let EntryDetails::ImportReport(r) = details;
    let json = DetailsJson {
        v: VERSION,
        import_report: ReportJson {
            file_name: r.file_name.clone(),
            format: r.format.as_str().to_owned(),
            imported_at: r.imported_at.map(codec::format_timestamp).transpose()?,
            counts: CountsJson {
                accounts: r.counts.accounts,
                categories: r.counts.categories,
                transactions: r.counts.transactions,
                prices: r.counts.prices,
                securities: r.counts.securities,
                first_date: r.counts.first_date.map(date_text),
                last_date: r.counts.last_date.map(date_text),
            },
            suggested_name: r.suggested_name.clone(),
            suggested_currency: r.suggested_currency.clone(),
            adjustments: r
                .adjustments
                .iter()
                .map(|a| AdjustmentJson {
                    kind: a.kind.code().to_owned(),
                    item: item_json(&a.item),
                    from: a.from.clone(),
                    to: a.to.clone(),
                })
                .collect(),
            not_imported: r
                .not_imported
                .iter()
                .map(|(k, n)| (k.code().to_owned(), *n))
                .collect(),
            split_action_as_number: r.split_action_as_number,
            may_be_open: r.may_be_open,
            balances_checked: r.balances_checked,
        },
    };
    serde_json::to_string(&json).map_err(|_| StorageError::InvalidInput)
}

pub(crate) fn decode_details(text: &str) -> Result<EntryDetails, StorageError> {
    let json: DetailsJson = serde_json::from_str(text).map_err(|_| bad())?;
    if json.v != VERSION {
        return Err(bad());
    }
    let r = json.import_report;
    let timestamp =
        |t: &str| -> Result<Timestamp, StorageError> { codec::parse_timestamp(t).ok_or_else(bad) };
    let mut adjustments = Vec::with_capacity(r.adjustments.len());
    for a in r.adjustments {
        adjustments.push(Adjustment {
            kind: AdjustmentKind::from_code(&a.kind).ok_or_else(bad)?,
            item: item(a.item)?,
            from: a.from,
            to: a.to,
        });
    }
    let mut not_imported = Vec::with_capacity(r.not_imported.len());
    for (code, n) in r.not_imported {
        not_imported.push((NotImportedKind::from_code(&code).ok_or_else(bad)?, n));
    }
    Ok(EntryDetails::ImportReport(ImportReport {
        file_name: r.file_name,
        format: ForeignFormat::from_str_code(&r.format).ok_or_else(bad)?,
        imported_at: r.imported_at.as_deref().map(timestamp).transpose()?,
        counts: ImportCounts {
            accounts: r.counts.accounts,
            categories: r.counts.categories,
            transactions: r.counts.transactions,
            prices: r.counts.prices,
            securities: r.counts.securities,
            first_date: r.counts.first_date.as_deref().map(date).transpose()?,
            last_date: r.counts.last_date.as_deref().map(date).transpose()?,
        },
        suggested_name: r.suggested_name,
        suggested_currency: r.suggested_currency,
        adjustments,
        not_imported,
        split_action_as_number: r.split_action_as_number,
        may_be_open: r.may_be_open,
        balances_checked: r.balances_checked,
    }))
}
