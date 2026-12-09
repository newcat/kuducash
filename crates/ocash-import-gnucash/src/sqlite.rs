//! Reading a GnuCash SQLite book into the raw model (FEAT-IMPORT-GNUCASH 3). The
//! connection is read-only and immutable (`source::open_gnucash_sqlite`).

use std::collections::{HashMap, HashSet};

use ocash_app::import::{ImportError, ImportJob};
use rusqlite::{Connection, OptionalExtension, Row};

use crate::raw::{
    GncAccount, GncBook, GncCommodity, GncPrice, GncSplit, GncTransaction, Rational,
    is_currency_namespace, parse_timestamp,
};
use crate::slots::{self, Slot, SlotValue};

/// Rows read between two checks of the cancel flag.
const CANCEL_EVERY: u64 = 1000;

const BUSINESS_TABLES: &[&str] = &[
    "customers",
    "vendors",
    "employees",
    "jobs",
    "invoices",
    "billterms",
    "taxtables",
];

fn sql(_: rusqlite::Error) -> ImportError {
    ImportError::Unreadable
}

/// Reads a whole GnuCash SQLite book. Progress counts rows read.
pub fn read_sqlite(conn: &Connection, job: &ImportJob) -> Result<GncBook, ImportError> {
    let mut reader = SqlReader {
        conn,
        job,
        rows: 0,
        slots: HashMap::new(),
    };
    reader.read()
}

struct SlotRow {
    name: String,
    slot_type: i64,
    string: Option<String>,
    guid: Option<String>,
    numeric: Option<(i64, i64)>,
}

struct SqlReader<'a> {
    conn: &'a Connection,
    job: &'a ImportJob,
    rows: u64,
    slots: HashMap<String, Vec<SlotRow>>,
}

impl SqlReader<'_> {
    fn tick(&mut self) -> Result<(), ImportError> {
        self.rows += 1;
        self.job.advance(1);
        if self.rows.is_multiple_of(CANCEL_EVERY) && self.job.cancel_flag().is_cancelled() {
            return Err(ImportError::Cancelled);
        }
        Ok(())
    }

    fn table_exists(&self, table: &str) -> Result<bool, ImportError> {
        self.conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)
            .map_err(sql)
    }

    /// The number of rows of `table`; 0 when an older book doesn't have it.
    fn count(&self, table: &str) -> Result<u64, ImportError> {
        if !self.table_exists(table)? {
            return Ok(0);
        }
        // `table` is one of our constants, never file content.
        let n: i64 = self
            .conn
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .map_err(sql)?;
        Ok(u64::try_from(n).unwrap_or(0))
    }

    fn read(&mut self) -> Result<GncBook, ImportError> {
        if self.job.cancel_flag().is_cancelled() {
            return Err(ImportError::Cancelled);
        }
        let mut book = GncBook::default();
        let total: i64 = self
            .conn
            .query_row(
                "SELECT (SELECT count(*) FROM transactions) + (SELECT count(*) FROM splits)",
                [],
                |r| r.get(0),
            )
            .map_err(sql)?;
        self.job.set_total(u64::try_from(total).unwrap_or(0));

        let books: Vec<(String, Option<String>, Option<String>)> = self
            .conn
            .prepare("SELECT guid, root_account_guid, root_template_guid FROM books")
            .map_err(sql)?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(sql)?
            .collect::<Result<_, _>>()
            .map_err(sql)?;
        let [(book_guid, root, template_root)] = books.as_slice() else {
            return Err(ImportError::Unreadable);
        };
        self.load_slots()?;

        let (split_action, options, reports) = slots::book_flags(&self.slots_of(book_guid));
        book.split_action_as_number = split_action;
        book.not_imported.book_options = u64::from(options);
        book.not_imported.report_settings = u64::from(reports);

        let commodities = self.commodities(&mut book)?;
        let cmdty = |guid: Option<String>| -> Option<(String, String)> {
            guid.map(|g| {
                commodities
                    .get(&g)
                    .cloned()
                    // A reference to a commodity that isn't there: the mapping reports it.
                    .unwrap_or_else(|| (String::new(), g))
            })
        };

        let mut stmt = self
            .conn
            .prepare(
                "SELECT guid, name, account_type, commodity_guid, parent_guid, code, \
                 description, hidden, placeholder FROM accounts",
            )
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(r) = rows.next().map_err(sql)? {
            let guid: String = r.get(0).map_err(sql)?;
            let mut account_slots = slots::account_slots(&self.slots_of(&guid));
            account_slots.hidden |= r.get::<_, Option<i64>>(7).map_err(sql)?.unwrap_or(0) != 0;
            account_slots.placeholder |= r.get::<_, Option<i64>>(8).map_err(sql)?.unwrap_or(0) != 0;
            book.accounts.push(GncAccount {
                guid,
                name: text(r, 1)?,
                kind: r.get(2).map_err(sql)?,
                commodity: cmdty(r.get(3).map_err(sql)?),
                parent: r
                    .get::<_, Option<String>>(4)
                    .map_err(sql)?
                    .filter(|p| !p.is_empty()),
                code: text(r, 5)?,
                description: text(r, 6)?,
                slots: account_slots,
            });
        }
        drop(rows);
        drop(stmt);

        let has_root = |guid: &Option<String>| -> Option<String> {
            guid.as_ref()
                .filter(|g| book.accounts.iter().any(|a| &a.guid == *g))
                .cloned()
        };
        book.root = has_root(root);
        book.template_root = has_root(template_root);
        let template = template_accounts(&book);

        book.not_imported.lots = self.count("lots")?;
        book.not_imported.scheduled = self.count("schedxactions")?;
        book.not_imported.budgets = self.count("budgets")?;
        for table in BUSINESS_TABLES {
            book.not_imported.business += self.count(table)?;
        }

        let mut splits = self.splits()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT guid, currency_guid, num, post_date, enter_date, description \
                 FROM transactions ORDER BY rowid",
            )
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(r) = rows.next().map_err(sql)? {
            self.tick()?;
            let guid: String = r.get(0).map_err(sql)?;
            let txn_splits = splits.remove(&guid).unwrap_or_default();
            let is_template =
                !txn_splits.is_empty() && txn_splits.iter().all(|s| template.contains(&s.account));
            if is_template {
                continue;
            }
            let flags = slots::transaction_slots(&self.slots_of(&guid));
            book.transactions.push(GncTransaction {
                currency: cmdty(r.get(1).map_err(sql)?)
                    .unwrap_or_else(|| (String::new(), String::new())),
                num: text(r, 2)?,
                post_date: timestamp(r, 3)?,
                entered: timestamp(r, 4)?,
                description: text(r, 5)?,
                notes: flags.notes,
                void_reason: flags.void_reason,
                has_link: flags.has_link,
                has_online: flags.has_online,
                splits: txn_splits,
                guid,
            });
        }
        drop(rows);
        drop(stmt);

        let mut stmt = self
            .conn
            .prepare(
                "SELECT commodity_guid, currency_guid, date, value_num, value_denom FROM prices",
            )
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(r) = rows.next().map_err(sql)? {
            let (Some(commodity), Some(currency)) =
                (cmdty(r.get(0).map_err(sql)?), cmdty(r.get(1).map_err(sql)?))
            else {
                return Err(ImportError::Unreadable);
            };
            // Prices in or of the skipped template commodity are dropped with it.
            if commodity.0 == "template" || currency.0 == "template" {
                continue;
            }
            book.prices.push(GncPrice {
                commodity,
                currency,
                time: timestamp(r, 2)?.ok_or(ImportError::Unreadable)?,
                value: Rational {
                    num: r.get(3).map_err(sql)?,
                    denom: r.get(4).map_err(sql)?,
                },
            });
        }
        drop(rows);
        drop(stmt);

        book.locked = self.count("gnclock")? > 0;
        book.sort();
        Ok(book)
    }

    /// Every commodity by GUID as (namespace, mnemonic); the listed ones go into `book`.
    fn commodities(
        &self,
        book: &mut GncBook,
    ) -> Result<HashMap<String, (String, String)>, ImportError> {
        let mut map = HashMap::new();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT guid, namespace, mnemonic, fullname, fraction, quote_flag, \
                 quote_source, quote_tz FROM commodities ORDER BY rowid",
            )
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(r) = rows.next().map_err(sql)? {
            let guid: String = r.get(0).map_err(sql)?;
            let namespace: String = r.get(1).map_err(sql)?;
            let mnemonic: String = r.get(2).map_err(sql)?;
            map.insert(guid, (namespace.clone(), mnemonic.clone()));
            if namespace == "template" {
                continue;
            }
            let commodity = if is_currency_namespace(&namespace) {
                GncCommodity {
                    namespace,
                    mnemonic,
                    fullname: String::new(),
                    fraction: 0,
                    quote_settings: false,
                }
            } else {
                let non_empty = |i| -> Result<bool, ImportError> {
                    Ok(r.get::<_, Option<String>>(i)
                        .map_err(sql)?
                        .is_some_and(|s| !s.trim().is_empty()))
                };
                GncCommodity {
                    namespace,
                    mnemonic,
                    fullname: text(r, 3)?,
                    fraction: r.get(4).map_err(sql)?,
                    quote_settings: r.get::<_, Option<i64>>(5).map_err(sql)?.unwrap_or(0) != 0
                        || non_empty(6)?
                        || non_empty(7)?,
                }
            };
            book.commodities.push(commodity);
        }
        Ok(map)
    }

    /// Every split, by transaction, in the order GnuCash wrote them.
    fn splits(&mut self) -> Result<HashMap<String, Vec<GncSplit>>, ImportError> {
        let mut by_txn: HashMap<String, Vec<GncSplit>> = HashMap::new();
        let conn = self.conn;
        let mut stmt = conn
            .prepare(
                "SELECT guid, tx_guid, account_guid, memo, action, reconcile_state, \
                 reconcile_date, value_num, value_denom, quantity_num, quantity_denom \
                 FROM splits ORDER BY rowid",
            )
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(r) = rows.next().map_err(sql)? {
            self.tick()?;
            let guid: String = r.get(0).map_err(sql)?;
            let flags = slots::split_slots(&self.slots_of(&guid));
            let state: String = text(r, 5)?;
            by_txn
                .entry(r.get(1).map_err(sql)?)
                .or_default()
                .push(GncSplit {
                    account: text(r, 2)?,
                    memo: text(r, 3)?,
                    action: text(r, 4)?,
                    reconcile: state.chars().next().unwrap_or('n'),
                    reconcile_date: timestamp(r, 6)?,
                    value: Rational {
                        num: r.get(7).map_err(sql)?,
                        denom: r.get(8).map_err(sql)?,
                    },
                    quantity: Rational {
                        num: r.get(9).map_err(sql)?,
                        denom: r.get(10).map_err(sql)?,
                    },
                    void_former_value: flags.void_former_value,
                    void_former_amount: flags.void_former_amount,
                    has_online: flags.has_online,
                    guid,
                });
        }
        Ok(by_txn)
    }

    fn load_slots(&mut self) -> Result<(), ImportError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT obj_guid, name, slot_type, string_val, guid_val, numeric_val_num, \
                 numeric_val_denom FROM slots ORDER BY id",
            )
            .map_err(sql)?;
        let mut rows = stmt.query([]).map_err(sql)?;
        while let Some(r) = rows.next().map_err(sql)? {
            let num: Option<i64> = r.get(5).map_err(sql)?;
            let denom: Option<i64> = r.get(6).map_err(sql)?;
            self.slots
                .entry(r.get(0).map_err(sql)?)
                .or_default()
                .push(SlotRow {
                    name: r.get(1).map_err(sql)?,
                    slot_type: r.get(2).map_err(sql)?,
                    string: r.get(3).map_err(sql)?,
                    guid: r.get(4).map_err(sql)?,
                    numeric: num.zip(denom),
                });
        }
        Ok(())
    }

    /// An object's slots with full paths; frames are followed through `guid_val`.
    fn slots_of(&self, guid: &str) -> Vec<Slot> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        self.collect_slots(guid, &mut out, &mut seen);
        out
    }

    fn collect_slots(&self, owner: &str, out: &mut Vec<Slot>, seen: &mut HashSet<String>) {
        // A damaged file could link frames in a cycle.
        if !seen.insert(owner.to_owned()) {
            return;
        }
        for row in self.slots.get(owner).into_iter().flatten() {
            let value = match row.slot_type {
                4 => SlotValue::Str(row.string.clone().unwrap_or_default()),
                3 => row.numeric.map_or(SlotValue::Other, |(num, denom)| {
                    SlotValue::Numeric(Rational { num, denom })
                }),
                9 => SlotValue::Frame,
                _ => SlotValue::Other,
            };
            let frame = value == SlotValue::Frame;
            out.push(Slot {
                path: row.name.clone(),
                value,
            });
            if frame && let Some(child) = &row.guid {
                self.collect_slots(child, out, seen);
            }
        }
    }
}

fn text(r: &Row<'_>, i: usize) -> Result<String, ImportError> {
    Ok(r.get::<_, Option<String>>(i)
        .map_err(sql)?
        .unwrap_or_default())
}

/// A timestamp column; `None` when empty or at the epoch, unreadable when malformed.
fn timestamp(r: &Row<'_>, i: usize) -> Result<Option<jiff::Timestamp>, ImportError> {
    match r
        .get::<_, Option<String>>(i)
        .optional()
        .map_err(sql)?
        .flatten()
    {
        None => Ok(None),
        Some(t) if t.trim().is_empty() => Ok(None),
        Some(t) => match parse_timestamp(&t) {
            Some(ts) => Ok(Some(ts)),
            None if t.starts_with("1970-01-01 00:00:00") || t == "19700101000000" => Ok(None),
            None => Err(ImportError::Unreadable),
        },
    }
}

/// The template root and every account below it.
fn template_accounts(book: &GncBook) -> HashSet<String> {
    let mut set = HashSet::new();
    let Some(root) = &book.template_root else {
        return set;
    };
    set.insert(root.clone());
    loop {
        let before = set.len();
        for a in &book.accounts {
            if a.parent.as_ref().is_some_and(|p| set.contains(p)) {
                set.insert(a.guid.clone());
            }
        }
        if set.len() == before {
            return set;
        }
    }
}
