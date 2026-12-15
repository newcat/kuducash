//! `GncFixture`: one logical GnuCash book, written as GnuCash 5 writes it, as XML
//! (compressed or not) or SQLite. Tests describe a book once and read every format.
#![allow(dead_code)]

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;

/// An account of the fixture, by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountRef(pub usize);

/// A transaction of the fixture, by index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TxnRef(pub usize);

#[derive(Debug, Clone)]
pub struct FCommodity {
    pub guid: String,
    pub namespace: String,
    pub mnemonic: String,
    pub fullname: String,
    pub fraction: i64,
    pub get_quotes: bool,
    pub quote_source: String,
}

#[derive(Debug, Clone)]
pub struct FAccount {
    pub guid: String,
    pub name: String,
    pub gnc_type: String,
    /// (namespace, mnemonic)
    pub commodity: (String, String),
    pub parent: Option<usize>,
    pub code: String,
    pub description: String,
    pub notes: Option<String>,
    pub hidden: bool,
    pub placeholder: bool,
    pub opening_balance: bool,
    /// Further string slots, e.g. ("color", "#ff0000"), ("assoc_uri", "file:///x").
    pub slots: Vec<(String, String)>,
    pub lots: u32,
}

#[derive(Debug, Clone)]
pub struct FSplit {
    pub guid: String,
    pub account: usize,
    pub value: String,
    pub quantity: String,
    pub memo: String,
    pub action: String,
    pub reconcile: char,
    /// A GnuCash timestamp text, e.g. "2020-04-30 10:59:00 +0000".
    pub reconcile_date: Option<String>,
    pub void_former_value: Option<String>,
    pub void_former_amount: Option<String>,
    pub slots: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct FTxn {
    pub guid: String,
    pub currency: (String, String),
    pub num: String,
    pub post: String,
    pub entered: Option<String>,
    pub description: String,
    pub notes: Option<String>,
    pub void_reason: Option<String>,
    pub slots: Vec<(String, String)>,
    pub splits: Vec<FSplit>,
}

#[derive(Debug, Clone)]
pub struct FPrice {
    pub guid: String,
    pub commodity: (String, String),
    pub currency: (String, String),
    pub time: String,
    pub source: String,
    pub value: String,
}

#[derive(Debug, Clone, Default)]
pub struct GncFixture {
    pub commodities: Vec<FCommodity>,
    pub accounts: Vec<FAccount>,
    pub txns: Vec<FTxn>,
    pub prices: Vec<FPrice>,
    /// Book slots as (path with '/', value) string slots.
    pub book_slots: Vec<(String, String)>,
    pub scheduled: u32,
    pub budgets: u32,
    pub customers: u32,
    pub vendors: u32,
    pub invoices: u32,
    pub lock: bool,
    pub gnclock_row: bool,
    next: u64,
}

const BOOK_GUID: &str = "b0000000000000000000000000000001";
const ROOT_GUID: &str = "a0000000000000000000000000000000";
const TEMPLATE_ROOT_GUID: &str = "a00000000000000000000000000000ff";

fn split_commodity(spec: &str) -> (String, String) {
    match spec.split_once(':') {
        Some((ns, sym)) => (ns.to_owned(), sym.to_owned()),
        None => ("CURRENCY".to_owned(), spec.to_owned()),
    }
}

/// A full GnuCash timestamp from "YYYY-MM-DD" (at GnuCash's neutral 10:59 UTC) or a
/// full timestamp text.
fn full_ts(text: &str) -> String {
    if text.len() == 10 {
        format!("{text} 10:59:00 +0000")
    } else {
        text.to_owned()
    }
}

/// The SQLite form of a GnuCash timestamp: UTC, no zone.
fn sql_ts(text: &str) -> String {
    let full = full_ts(text);
    let mut parts = full.split(' ');
    let date = parts.next().unwrap();
    let time = parts.next().unwrap();
    let zone = parts.next().unwrap_or("+0000");
    let sign: i64 = if zone.starts_with('-') { -1 } else { 1 };
    let off = sign
        * (zone[1..3].parse::<i64>().unwrap() * 3600 + zone[3..5].parse::<i64>().unwrap() * 60);
    let ymd: Vec<i64> = date.split('-').map(|x| x.parse().unwrap()).collect();
    let hms: Vec<i64> = time.split(':').map(|x| x.parse().unwrap()).collect();
    // Days from civil (Howard Hinnant's algorithm), to apply the offset exactly.
    let (y, m, d) = (ymd[0], ymd[1], ymd[2]);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + hms[0] * 3600 + hms[1] * 60 + hms[2] - off;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn rational(text: &str) -> (i64, i64) {
    let (n, d) = text.split_once('/').unwrap();
    (n.parse().unwrap(), d.parse().unwrap())
}

impl GncFixture {
    pub fn new() -> GncFixture {
        GncFixture::default()
    }

    fn guid(&mut self, kind: u8) -> String {
        self.next += 1;
        format!("{kind:x}{:031x}", self.next)
    }

    pub fn currency(&mut self, code: &str) -> &mut GncFixture {
        let guid = self.guid(0xc);
        self.commodities.push(FCommodity {
            guid,
            namespace: "CURRENCY".to_owned(),
            mnemonic: code.to_owned(),
            fullname: String::new(),
            fraction: 100,
            get_quotes: false,
            quote_source: "currency".to_owned(),
        });
        self
    }

    pub fn security(&mut self, ns: &str, sym: &str, name: &str, fraction: i64) -> &mut GncFixture {
        let guid = self.guid(0xc);
        self.commodities.push(FCommodity {
            guid,
            namespace: ns.to_owned(),
            mnemonic: sym.to_owned(),
            fullname: name.to_owned(),
            fraction,
            get_quotes: false,
            quote_source: String::new(),
        });
        self
    }

    /// Adds the account at `path` ("Assets:Checking"); its parent must exist already.
    /// `commodity` is an ISO code or "NAMESPACE:SYMBOL".
    pub fn account(&mut self, path: &str, gnc_type: &str, commodity: &str) -> AccountRef {
        let (parent_path, name) = match path.rsplit_once(':') {
            Some((p, n)) => (Some(p), n),
            None => (None, path),
        };
        let parent = parent_path.map(|p| self.find(p).0);
        let guid = self.guid(0xa);
        self.accounts.push(FAccount {
            guid,
            name: name.to_owned(),
            gnc_type: gnc_type.to_owned(),
            commodity: split_commodity(commodity),
            parent,
            code: String::new(),
            description: String::new(),
            notes: None,
            hidden: false,
            placeholder: false,
            opening_balance: false,
            slots: Vec::new(),
            lots: 0,
        });
        AccountRef(self.accounts.len() - 1)
    }

    /// The account at `path`, by exact names.
    pub fn find(&self, path: &str) -> AccountRef {
        let mut parent: Option<usize> = None;
        for name in path.split(':') {
            let i = self
                .accounts
                .iter()
                .position(|a| a.parent == parent && a.name == name)
                .unwrap_or_else(|| panic!("no account {path}"));
            parent = Some(i);
        }
        AccountRef(parent.unwrap())
    }

    pub fn acct(&mut self, a: AccountRef) -> &mut FAccount {
        &mut self.accounts[a.0]
    }

    /// Adds a transaction. `post` is "YYYY-MM-DD" or a full GnuCash timestamp; each split
    /// is (account, value "num/denom", quantity "num/denom").
    pub fn txn(
        &mut self,
        post: &str,
        desc: &str,
        currency: &str,
        splits: &[(AccountRef, &str, &str)],
    ) -> TxnRef {
        let guid = self.guid(0x7);
        let splits = splits
            .iter()
            .map(|(a, v, q)| FSplit {
                guid: self.guid(0x5),
                account: a.0,
                value: (*v).to_owned(),
                quantity: (*q).to_owned(),
                memo: String::new(),
                action: String::new(),
                reconcile: 'n',
                reconcile_date: None,
                void_former_value: None,
                void_former_amount: None,
                slots: Vec::new(),
            })
            .collect();
        self.txns.push(FTxn {
            guid,
            currency: split_commodity(currency),
            num: String::new(),
            post: full_ts(post),
            entered: Some("2024-01-01 12:00:00 +0000".to_owned()),
            description: desc.to_owned(),
            notes: None,
            void_reason: None,
            slots: Vec::new(),
            splits,
        });
        TxnRef(self.txns.len() - 1)
    }

    pub fn tx(&mut self, t: TxnRef) -> &mut FTxn {
        &mut self.txns[t.0]
    }

    /// Voids a transaction the way GnuCash does: values and quantities become zero, the
    /// originals move to slots, every split is `v`.
    pub fn void(&mut self, t: TxnRef, reason: &str) {
        let txn = &mut self.txns[t.0];
        txn.void_reason = Some(reason.to_owned());
        for s in &mut txn.splits {
            s.void_former_value = Some(std::mem::replace(&mut s.value, "0/1".to_owned()));
            s.void_former_amount = Some(std::mem::replace(&mut s.quantity, "0/1".to_owned()));
            s.reconcile = 'v';
        }
    }

    /// Adds a price. `time` is "YYYY-MM-DD" or a full timestamp.
    pub fn price(&mut self, commodity: &str, currency: &str, time: &str, value: &str) {
        let guid = self.guid(0xd);
        self.prices.push(FPrice {
            guid,
            commodity: split_commodity(commodity),
            currency: split_commodity(currency),
            time: full_ts(time),
            source: "user:price".to_owned(),
            value: value.to_owned(),
        });
    }

    pub fn book_slot(&mut self, path: &str, value: &str) {
        self.book_slots.push((path.to_owned(), value.to_owned()));
    }

    pub fn scheduled(&mut self, n: u32) -> &mut GncFixture {
        self.scheduled = n;
        self
    }
    pub fn budget(&mut self, n: u32) -> &mut GncFixture {
        self.budgets = n;
        self
    }
    pub fn customer(&mut self, n: u32) -> &mut GncFixture {
        self.customers = n;
        self
    }
    pub fn invoice(&mut self, n: u32) -> &mut GncFixture {
        self.invoices = n;
        self
    }

    fn root_commodity(&self) -> (String, String) {
        self.commodities
            .iter()
            .find(|c| c.namespace == "CURRENCY")
            .map(|c| (c.namespace.clone(), c.mnemonic.clone()))
            .unwrap_or_else(|| ("CURRENCY".to_owned(), "EUR".to_owned()))
    }

    fn parent_guid(&self, a: &FAccount) -> String {
        a.parent
            .map(|p| self.accounts[p].guid.clone())
            .unwrap_or_else(|| ROOT_GUID.to_owned())
    }

    // ---------------------------------------------------------------- XML

    pub fn to_xml(&self) -> String {
        let mut x = String::new();
        x.push_str("<?xml version=\"1.0\" encoding=\"utf-8\" ?>\n<gnc-v2\n");
        for ns in [
            "gnc",
            "act",
            "book",
            "cd",
            "cmdty",
            "price",
            "slot",
            "split",
            "sx",
            "trn",
            "ts",
            "fs",
            "bgt",
            "recurrence",
            "lot",
            "addr",
            "billterm",
            "bt-days",
            "bt-prox",
            "cust",
            "employee",
            "entry",
            "invoice",
            "job",
            "order",
            "owner",
            "taxtable",
            "tte",
            "vendor",
        ] {
            let _ = writeln!(x, "     xmlns:{ns}=\"http://www.gnucash.org/XML/{ns}\"");
        }
        x.push_str(">\n<gnc:count-data cd:type=\"book\">1</gnc:count-data>\n");
        x.push_str("<gnc:book version=\"2.0.0\">\n");
        let _ = writeln!(x, "<book:id type=\"guid\">{BOOK_GUID}</book:id>");
        if !self.book_slots.is_empty() {
            x.push_str("<book:slots>\n");
            write_slot_tree(&mut x, &self.book_slots);
            x.push_str("</book:slots>\n");
        }
        let _ = writeln!(
            x,
            "<gnc:count-data cd:type=\"commodity\">{}</gnc:count-data>",
            self.commodities.len()
        );
        let _ = writeln!(
            x,
            "<gnc:count-data cd:type=\"account\">{}</gnc:count-data>",
            self.accounts.len() + 1
        );
        let _ = writeln!(
            x,
            "<gnc:count-data cd:type=\"transaction\">{}</gnc:count-data>",
            self.txns.len()
        );
        for c in &self.commodities {
            x.push_str("<gnc:commodity version=\"2.0.0\">\n");
            let _ = writeln!(x, "  <cmdty:space>{}</cmdty:space>", esc(&c.namespace));
            let _ = writeln!(x, "  <cmdty:id>{}</cmdty:id>", esc(&c.mnemonic));
            if c.namespace == "CURRENCY" {
                x.push_str("  <cmdty:get_quotes/>\n  <cmdty:quote_source>currency</cmdty:quote_source>\n  <cmdty:quote_tz/>\n");
            } else {
                let _ = writeln!(x, "  <cmdty:name>{}</cmdty:name>", esc(&c.fullname));
                let _ = writeln!(x, "  <cmdty:fraction>{}</cmdty:fraction>", c.fraction);
                if c.get_quotes {
                    x.push_str("  <cmdty:get_quotes/>\n");
                }
                if !c.quote_source.is_empty() {
                    let _ = writeln!(
                        x,
                        "  <cmdty:quote_source>{}</cmdty:quote_source>",
                        esc(&c.quote_source)
                    );
                }
            }
            x.push_str("</gnc:commodity>\n");
        }
        if !self.prices.is_empty() {
            x.push_str("<gnc:pricedb version=\"1\">\n");
            for p in &self.prices {
                x.push_str("  <price>\n");
                let _ = writeln!(x, "    <price:id type=\"guid\">{}</price:id>", p.guid);
                write_cmdty(&mut x, "price:commodity", &p.commodity);
                write_cmdty(&mut x, "price:currency", &p.currency);
                let _ = writeln!(
                    x,
                    "    <price:time>\n      <ts:date>{}</ts:date>\n    </price:time>",
                    p.time
                );
                let _ = writeln!(x, "    <price:source>{}</price:source>", esc(&p.source));
                let _ = writeln!(x, "    <price:value>{}</price:value>", p.value);
                x.push_str("  </price>\n");
            }
            x.push_str("</gnc:pricedb>\n");
        }
        write_xml_account(
            &mut x,
            ROOT_GUID,
            "Root Account",
            "ROOT",
            &self.root_commodity(),
            None,
            &[],
            0,
        );
        for a in &self.accounts {
            let mut slots: Vec<(String, String)> = Vec::new();
            if let Some(n) = &a.notes {
                slots.push(("notes".into(), n.clone()));
            }
            if a.hidden {
                slots.push(("hidden".into(), "true".into()));
            }
            if a.placeholder {
                slots.push(("placeholder".into(), "true".into()));
            }
            if a.opening_balance {
                slots.push(("equity-type".into(), "opening-balance".into()));
            }
            slots.extend(a.slots.iter().cloned());
            let mut body = String::new();
            if !a.code.is_empty() {
                let _ = writeln!(body, "  <act:code>{}</act:code>", esc(&a.code));
            }
            if !a.description.is_empty() {
                let _ = writeln!(
                    body,
                    "  <act:description>{}</act:description>",
                    esc(&a.description)
                );
            }
            write_xml_account_full(
                &mut x,
                &a.guid,
                &a.name,
                &a.gnc_type,
                &a.commodity,
                Some(&self.parent_guid(a)),
                &slots,
                a.lots,
                &body,
                &mut LotIds(a.guid.clone()),
            );
        }
        for t in &self.txns {
            self.write_xml_txn(&mut x, t);
        }
        if self.scheduled > 0 {
            x.push_str("<gnc:template-transactions>\n");
            write_xml_account(
                &mut x,
                TEMPLATE_ROOT_GUID,
                "Template Root",
                "ROOT",
                &("template".to_owned(), "template".to_owned()),
                None,
                &[],
                0,
            );
            for i in 0..self.scheduled {
                let acct = template_account_guid(i);
                write_xml_account(
                    &mut x,
                    &acct,
                    &acct,
                    "BANK",
                    &("template".to_owned(), "template".to_owned()),
                    Some(TEMPLATE_ROOT_GUID),
                    &[],
                    0,
                );
                let t = self.template_txn(i);
                self.write_xml_txn(&mut x, &t);
            }
            x.push_str("</gnc:template-transactions>\n");
            for i in 0..self.scheduled {
                let _ = writeln!(
                    x,
                    "<gnc:schedxaction version=\"2.0.0\">\n  <sx:id type=\"guid\">e{i:031x}</sx:id>\n  <sx:name>Scheduled {i}</sx:name>\n  <sx:templ-acct type=\"guid\">{}</sx:templ-acct>\n</gnc:schedxaction>",
                    template_account_guid(i)
                );
            }
        }
        for i in 0..self.budgets {
            let _ = writeln!(
                x,
                "<gnc:budget version=\"2.0.0\">\n  <bgt:id type=\"guid\">f{i:031x}</bgt:id>\n  <bgt:name>Budget</bgt:name>\n  <bgt:num-periods>12</bgt:num-periods>\n</gnc:budget>"
            );
        }
        for i in 0..self.customers {
            let _ = writeln!(
                x,
                "<gnc:GncCustomer version=\"2.0.0\">\n  <cust:guid type=\"guid\">1{i:031x}</cust:guid>\n  <cust:name>Customer</cust:name>\n  <cust:slots>\n    <slot>\n      <slot:key>x</slot:key>\n      <slot:value type=\"string\">y</slot:value>\n    </slot>\n  </cust:slots>\n</gnc:GncCustomer>"
            );
        }
        for i in 0..self.vendors {
            let _ = writeln!(
                x,
                "<gnc:GncVendor version=\"2.0.0\">\n  <vendor:guid type=\"guid\">2{i:031x}</vendor:guid>\n</gnc:GncVendor>"
            );
        }
        for i in 0..self.invoices {
            let _ = writeln!(
                x,
                "<gnc:GncInvoice version=\"2.0.0\">\n  <invoice:guid type=\"guid\">3{i:031x}</invoice:guid>\n  <invoice:id>{i:06}</invoice:id>\n</gnc:GncInvoice>"
            );
        }
        x.push_str("</gnc:book>\n</gnc-v2>\n\n<!-- Local variables: -->\n<!-- mode: xml        -->\n<!-- End: -->\n");
        x
    }

    fn template_txn(&self, i: u32) -> FTxn {
        let acct = self.accounts.len() + i as usize;
        FTxn {
            guid: format!("9{i:031x}"),
            currency: self.root_commodity(),
            num: String::new(),
            post: "2024-01-01 10:59:00 +0000".to_owned(),
            entered: Some("2024-01-01 12:00:00 +0000".to_owned()),
            description: "Template".to_owned(),
            notes: None,
            void_reason: None,
            slots: Vec::new(),
            splits: vec![FSplit {
                guid: format!("8{i:031x}"),
                account: acct,
                value: "0/1".to_owned(),
                quantity: "0/1".to_owned(),
                memo: String::new(),
                action: String::new(),
                reconcile: 'n',
                reconcile_date: None,
                void_former_value: None,
                void_former_amount: None,
                slots: Vec::new(),
            }],
        }
    }

    fn split_account_guid(&self, index: usize) -> String {
        if index < self.accounts.len() {
            self.accounts[index].guid.clone()
        } else {
            template_account_guid((index - self.accounts.len()) as u32)
        }
    }

    fn write_xml_txn(&self, x: &mut String, t: &FTxn) {
        x.push_str("<gnc:transaction version=\"2.0.0\">\n");
        let _ = writeln!(x, "  <trn:id type=\"guid\">{}</trn:id>", t.guid);
        write_cmdty(x, "trn:currency", &t.currency);
        if !t.num.is_empty() {
            let _ = writeln!(x, "  <trn:num>{}</trn:num>", esc(&t.num));
        }
        let _ = writeln!(
            x,
            "  <trn:date-posted>\n    <ts:date>{}</ts:date>\n  </trn:date-posted>",
            t.post
        );
        if let Some(e) = &t.entered {
            let _ = writeln!(
                x,
                "  <trn:date-entered>\n    <ts:date>{e}</ts:date>\n  </trn:date-entered>"
            );
        }
        if t.description.is_empty() {
            x.push_str("  <trn:description/>\n");
        } else {
            let _ = writeln!(
                x,
                "  <trn:description>{}</trn:description>",
                esc(&t.description)
            );
        }
        let mut slots: Vec<(String, String)> = vec![("date-posted".into(), "GDATE".into())];
        if let Some(n) = &t.notes {
            slots.push(("notes".into(), n.clone()));
        }
        if let Some(r) = &t.void_reason {
            slots.push(("void-reason".into(), r.clone()));
            slots.push(("void-time".into(), "2024-02-01 10:00:00 +0000".into()));
            slots.push(("trans-read-only".into(), "Transaction Voided".into()));
        }
        slots.extend(t.slots.iter().cloned());
        x.push_str("  <trn:slots>\n");
        for (k, v) in &slots {
            if k == "date-posted" {
                let _ = writeln!(
                    x,
                    "    <slot>\n      <slot:key>date-posted</slot:key>\n      <slot:value type=\"gdate\">\n        <gdate>{}</gdate>\n      </slot:value>\n    </slot>",
                    &t.post[..10]
                );
            } else if k == "void-time" {
                let _ = writeln!(
                    x,
                    "    <slot>\n      <slot:key>void-time</slot:key>\n      <slot:value type=\"timespec\">\n        <ts:date>{v}</ts:date>\n      </slot:value>\n    </slot>"
                );
            } else {
                write_string_slot(x, k, v);
            }
        }
        x.push_str("  </trn:slots>\n  <trn:splits>\n");
        for s in &t.splits {
            x.push_str("    <trn:split>\n");
            let _ = writeln!(x, "      <split:id type=\"guid\">{}</split:id>", s.guid);
            if !s.memo.is_empty() {
                let _ = writeln!(x, "      <split:memo>{}</split:memo>", esc(&s.memo));
            }
            if !s.action.is_empty() {
                let _ = writeln!(x, "      <split:action>{}</split:action>", esc(&s.action));
            }
            let _ = writeln!(
                x,
                "      <split:reconciled-state>{}</split:reconciled-state>",
                s.reconcile
            );
            if let Some(d) = &s.reconcile_date {
                let _ = writeln!(
                    x,
                    "      <split:reconcile-date>\n        <ts:date>{}</ts:date>\n      </split:reconcile-date>",
                    full_ts(d)
                );
            }
            let _ = writeln!(x, "      <split:value>{}</split:value>", s.value);
            let _ = writeln!(x, "      <split:quantity>{}</split:quantity>", s.quantity);
            let _ = writeln!(
                x,
                "      <split:account type=\"guid\">{}</split:account>",
                self.split_account_guid(s.account)
            );
            let mut numeric: Vec<(&str, &String)> = Vec::new();
            if let Some(v) = &s.void_former_value {
                numeric.push(("void-former-value", v));
            }
            if let Some(v) = &s.void_former_amount {
                numeric.push(("void-former-amount", v));
            }
            if !numeric.is_empty() || !s.slots.is_empty() {
                x.push_str("      <split:slots>\n");
                for (k, v) in numeric {
                    let _ = writeln!(
                        x,
                        "        <slot>\n          <slot:key>{k}</slot:key>\n          <slot:value type=\"numeric\">{v}</slot:value>\n        </slot>"
                    );
                }
                for (k, v) in &s.slots {
                    write_string_slot(x, k, v);
                }
                x.push_str("      </split:slots>\n");
            }
            x.push_str("    </trn:split>\n");
        }
        x.push_str("  </trn:splits>\n</gnc:transaction>\n");
    }

    pub fn write_xml(&self, path: &Path, compressed: bool) {
        let xml = self.to_xml();
        if compressed {
            let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(xml.as_bytes()).unwrap();
            fs::write(path, enc.finish().unwrap()).unwrap();
        } else {
            fs::write(path, xml).unwrap();
        }
        if self.lock {
            let mut lck = path.as_os_str().to_owned();
            lck.push(".LCK");
            fs::write(Path::new(&lck), "").unwrap();
        }
    }

    // ---------------------------------------------------------------- SQLite

    pub fn write_sqlite(&self, path: &Path) {
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.execute_batch(SQL_SCHEMA).unwrap();
        let tx = conn.unchecked_transaction().unwrap();
        for (t, v) in [
            ("Gnucash", 5000000),
            ("Gnucash-Resave", 19920),
            ("books", 1),
            ("commodities", 1),
            ("accounts", 1),
            ("transactions", 4),
            ("splits", 5),
            ("prices", 3),
            ("slots", 4),
        ] {
            tx.execute(
                "INSERT INTO versions VALUES (?1, ?2)",
                rusqlite::params![t, v],
            )
            .unwrap();
        }
        if self.gnclock_row {
            tx.execute("INSERT INTO gnclock VALUES ('host', 4242)", [])
                .unwrap();
        }
        let template_root = (self.scheduled > 0).then_some(TEMPLATE_ROOT_GUID);
        tx.execute(
            "INSERT INTO books VALUES (?1, ?2, ?3)",
            rusqlite::params![
                BOOK_GUID,
                ROOT_GUID,
                template_root.unwrap_or(TEMPLATE_ROOT_GUID)
            ],
        )
        .unwrap();
        let mut slots = SlotWriter::default();
        slots.tree(&tx, BOOK_GUID, &self.book_slots);
        let cmdty_guid = |c: &(String, String)| -> String {
            self.commodities
                .iter()
                .find(|x| x.namespace == c.0 && x.mnemonic == c.1)
                .map(|x| x.guid.clone())
                .unwrap_or_else(|| format!("missing-{}-{}", c.0, c.1))
        };
        for c in &self.commodities {
            let currency = c.namespace == "CURRENCY";
            tx.execute(
                "INSERT INTO commodities VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7, ?8)",
                rusqlite::params![
                    c.guid,
                    c.namespace,
                    c.mnemonic,
                    if currency {
                        "Some currency".to_owned()
                    } else {
                        c.fullname.clone()
                    },
                    c.fraction,
                    i64::from(currency || c.get_quotes),
                    if c.quote_source.is_empty() {
                        None
                    } else {
                        Some(c.quote_source.clone())
                    },
                    if currency { Some(String::new()) } else { None },
                ],
            )
            .unwrap();
        }
        let template_cmdty = "c0000000000000000000000000template";
        if self.scheduled > 0 {
            tx.execute(
                "INSERT INTO commodities VALUES (?1, 'template', 'template', 'template', 'template', 1, 0, NULL, NULL)",
                [template_cmdty],
            )
            .unwrap();
        }
        tx.execute(
            "INSERT INTO accounts VALUES (?1, 'Root Account', 'ROOT', ?2, 100, 0, NULL, '', '', 0, 0)",
            rusqlite::params![ROOT_GUID, cmdty_guid(&self.root_commodity())],
        )
        .unwrap();
        for a in &self.accounts {
            tx.execute(
                "INSERT INTO accounts VALUES (?1, ?2, ?3, ?4, 100, 0, ?5, ?6, ?7, ?8, ?9)",
                rusqlite::params![
                    a.guid,
                    a.name,
                    a.gnc_type,
                    cmdty_guid(&a.commodity),
                    self.parent_guid(a),
                    a.code,
                    a.description,
                    i64::from(a.hidden),
                    i64::from(a.placeholder),
                ],
            )
            .unwrap();
            if let Some(n) = &a.notes {
                slots.string(&tx, &a.guid, "notes", n);
            }
            if a.opening_balance {
                slots.string(&tx, &a.guid, "equity-type", "opening-balance");
            }
            for (k, v) in &a.slots {
                slots.string(&tx, &a.guid, k, v);
            }
            for l in 0..a.lots {
                tx.execute(
                    "INSERT INTO lots VALUES (?1, ?2, 0)",
                    rusqlite::params![lot_guid(&a.guid, l), a.guid],
                )
                .unwrap();
            }
        }
        if self.scheduled > 0 {
            tx.execute(
                "INSERT INTO accounts VALUES (?1, 'Template Root', 'ROOT', ?2, 1, 0, NULL, '', '', 0, 0)",
                rusqlite::params![TEMPLATE_ROOT_GUID, template_cmdty],
            )
            .unwrap();
        }
        for i in 0..self.scheduled {
            let acct = template_account_guid(i);
            tx.execute(
                "INSERT INTO accounts VALUES (?1, ?1, 'BANK', ?2, 1, 0, ?3, '', '', 0, 0)",
                rusqlite::params![acct, template_cmdty, TEMPLATE_ROOT_GUID],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO schedxactions (guid, name, enabled, num_occur, rem_occur, auto_create, auto_notify, adv_creation, adv_notify, instance_count, template_act_guid) VALUES (?1, 'Scheduled', 1, 0, 0, 0, 0, 0, 0, 0, ?2)",
                rusqlite::params![format!("e{i:031x}"), acct],
            )
            .unwrap();
        }
        let all_txns: Vec<FTxn> = self
            .txns
            .iter()
            .cloned()
            .chain((0..self.scheduled).map(|i| self.template_txn(i)))
            .collect();
        for t in &all_txns {
            tx.execute(
                "INSERT INTO transactions VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    t.guid,
                    cmdty_guid(&t.currency),
                    t.num,
                    sql_ts(&t.post),
                    t.entered
                        .as_deref()
                        .map(sql_ts)
                        .unwrap_or_else(|| "1970-01-01 00:00:00".to_owned()),
                    t.description,
                ],
            )
            .unwrap();
            slots.gdate(&tx, &t.guid, "date-posted", &t.post[..10]);
            if let Some(n) = &t.notes {
                slots.string(&tx, &t.guid, "notes", n);
            }
            if let Some(r) = &t.void_reason {
                slots.string(&tx, &t.guid, "void-reason", r);
                slots.string(&tx, &t.guid, "trans-read-only", "Transaction Voided");
            }
            for (k, v) in &t.slots {
                slots.string(&tx, &t.guid, k, v);
            }
            for s in &t.splits {
                let (vn, vd) = rational(&s.value);
                let (qn, qd) = rational(&s.quantity);
                tx.execute(
                    "INSERT INTO splits VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL)",
                    rusqlite::params![
                        s.guid,
                        t.guid,
                        self.split_account_guid(s.account),
                        s.memo,
                        s.action,
                        s.reconcile.to_string(),
                        s.reconcile_date.as_deref().map(sql_ts).unwrap_or_else(|| "1970-01-01 00:00:00".to_owned()),
                        vn,
                        vd,
                        qn,
                        qd,
                    ],
                )
                .unwrap();
                if let Some(v) = &s.void_former_value {
                    slots.numeric(&tx, &s.guid, "void-former-value", v);
                }
                if let Some(v) = &s.void_former_amount {
                    slots.numeric(&tx, &s.guid, "void-former-amount", v);
                }
                for (k, v) in &s.slots {
                    slots.string(&tx, &s.guid, k, v);
                }
            }
        }
        for p in &self.prices {
            let (n, d) = rational(&p.value);
            tx.execute(
                "INSERT INTO prices VALUES (?1, ?2, ?3, ?4, ?5, 'last', ?6, ?7)",
                rusqlite::params![
                    p.guid,
                    cmdty_guid(&p.commodity),
                    cmdty_guid(&p.currency),
                    sql_ts(&p.time),
                    p.source,
                    n,
                    d
                ],
            )
            .unwrap();
        }
        for i in 0..self.budgets {
            tx.execute(
                "INSERT INTO budgets VALUES (?1, 'Budget', '', 12)",
                [format!("f{i:031x}")],
            )
            .unwrap();
        }
        for i in 0..self.customers {
            tx.execute(
                "INSERT INTO customers (guid, name, id, notes, active, discount_num, discount_denom, credit_num, credit_denom, currency, tax_override) VALUES (?1, 'Customer', ?2, '', 1, 0, 1, 0, 1, 'c', 0)",
                rusqlite::params![format!("1{i:031x}"), format!("{i:06}")],
            )
            .unwrap();
        }
        for i in 0..self.vendors {
            tx.execute(
                "INSERT INTO vendors (guid, name, id, notes, currency, active, tax_override) VALUES (?1, 'Vendor', ?2, '', 'c', 1, 0)",
                rusqlite::params![format!("2{i:031x}"), format!("{i:06}")],
            )
            .unwrap();
        }
        for i in 0..self.invoices {
            tx.execute(
                "INSERT INTO invoices (guid, id, date_opened, notes, active, currency) VALUES (?1, ?2, '2024-01-01 10:59:00', '', 1, 'c')",
                rusqlite::params![format!("3{i:031x}"), format!("{i:06}")],
            )
            .unwrap();
        }
        tx.commit().unwrap();
    }
}

fn template_account_guid(i: u32) -> String {
    format!("a1{i:030x}")
}

fn lot_guid(account: &str, l: u32) -> String {
    format!("{}{l:02x}", &account[..30])
}

struct LotIds(String);

fn write_cmdty(x: &mut String, tag: &str, c: &(String, String)) {
    let _ = writeln!(
        x,
        "  <{tag}>\n    <cmdty:space>{}</cmdty:space>\n    <cmdty:id>{}</cmdty:id>\n  </{tag}>",
        esc(&c.0),
        esc(&c.1)
    );
}

fn write_string_slot(x: &mut String, k: &str, v: &str) {
    let _ = writeln!(
        x,
        "    <slot>\n      <slot:key>{}</slot:key>\n      <slot:value type=\"string\">{}</slot:value>\n    </slot>",
        esc(k),
        esc(v)
    );
}

/// Writes string slots given as '/'-separated paths as nested frames.
fn write_slot_tree(x: &mut String, slots: &[(String, String)]) {
    let mut firsts: Vec<&str> = Vec::new();
    for (path, _) in slots {
        let first = path.split('/').next().unwrap();
        if !firsts.contains(&first) {
            firsts.push(first);
        }
    }
    for first in firsts {
        let leaf = slots.iter().find(|(p, _)| p == first);
        if let Some((_, v)) = leaf {
            write_string_slot(x, first, v);
            continue;
        }
        let children: Vec<(String, String)> = slots
            .iter()
            .filter_map(|(p, v)| {
                p.strip_prefix(first)
                    .and_then(|r| r.strip_prefix('/'))
                    .map(|r| (r.to_owned(), v.clone()))
            })
            .collect();
        let _ = writeln!(
            x,
            "<slot>\n  <slot:key>{}</slot:key>\n  <slot:value type=\"frame\">",
            esc(first)
        );
        write_slot_tree(x, &children);
        x.push_str("  </slot:value>\n</slot>\n");
    }
}

#[allow(clippy::too_many_arguments)]
fn write_xml_account(
    x: &mut String,
    guid: &str,
    name: &str,
    gnc_type: &str,
    commodity: &(String, String),
    parent: Option<&str>,
    slots: &[(String, String)],
    lots: u32,
) {
    write_xml_account_full(
        x,
        guid,
        name,
        gnc_type,
        commodity,
        parent,
        slots,
        lots,
        "",
        &mut LotIds(guid.to_owned()),
    );
}

#[allow(clippy::too_many_arguments)]
fn write_xml_account_full(
    x: &mut String,
    guid: &str,
    name: &str,
    gnc_type: &str,
    commodity: &(String, String),
    parent: Option<&str>,
    slots: &[(String, String)],
    lots: u32,
    body: &str,
    lot_ids: &mut LotIds,
) {
    x.push_str("<gnc:account version=\"2.0.0\">\n");
    let _ = writeln!(x, "  <act:name>{}</act:name>", esc(name));
    let _ = writeln!(x, "  <act:id type=\"guid\">{guid}</act:id>");
    let _ = writeln!(x, "  <act:type>{gnc_type}</act:type>");
    write_cmdty(x, "act:commodity", commodity);
    x.push_str("  <act:commodity-scu>100</act:commodity-scu>\n");
    x.push_str(body);
    if !slots.is_empty() {
        x.push_str("  <act:slots>\n");
        for (k, v) in slots {
            write_string_slot(x, k, v);
        }
        x.push_str("  </act:slots>\n");
    }
    if let Some(p) = parent {
        let _ = writeln!(x, "  <act:parent type=\"guid\">{p}</act:parent>");
    }
    if lots > 0 {
        x.push_str("  <act:lots>\n");
        for l in 0..lots {
            let _ = writeln!(
                x,
                "    <gnc:lot version=\"2.0.0\">\n      <lot:id type=\"guid\">{}</lot:id>\n    </gnc:lot>",
                lot_guid(&lot_ids.0, l)
            );
        }
        x.push_str("  </act:lots>\n");
    }
    x.push_str("</gnc:account>\n");
}

#[derive(Default)]
struct SlotWriter {
    next: u64,
}

impl SlotWriter {
    #[allow(clippy::too_many_arguments)]
    fn insert(
        &mut self,
        tx: &rusqlite::Connection,
        obj: &str,
        name: &str,
        slot_type: i64,
        string: Option<&str>,
        guid: Option<&str>,
        numeric: Option<(i64, i64)>,
        gdate: Option<&str>,
    ) {
        tx.execute(
            "INSERT INTO slots (obj_guid, name, slot_type, int64_val, string_val, double_val, timespec_val, guid_val, numeric_val_num, numeric_val_denom, gdate_val) VALUES (?1, ?2, ?3, 0, ?4, 0, NULL, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                obj,
                name,
                slot_type,
                string,
                guid,
                numeric.map_or(0, |n| n.0),
                numeric.map_or(1, |n| n.1),
                gdate
            ],
        )
        .unwrap();
    }

    fn string(&mut self, tx: &rusqlite::Connection, obj: &str, name: &str, v: &str) {
        self.insert(tx, obj, name, 4, Some(v), None, None, None);
    }

    fn numeric(&mut self, tx: &rusqlite::Connection, obj: &str, name: &str, v: &str) {
        self.insert(tx, obj, name, 3, None, None, Some(rational(v)), None);
    }

    fn gdate(&mut self, tx: &rusqlite::Connection, obj: &str, name: &str, v: &str) {
        self.insert(tx, obj, name, 10, None, None, None, Some(v));
    }

    /// String slots under '/'-separated paths, as GnuCash's SQL backend stores frames:
    /// a frame row whose `guid_val` is the owner of its children, with full path names.
    fn tree(&mut self, tx: &rusqlite::Connection, obj: &str, slots: &[(String, String)]) {
        self.tree_at(tx, obj, "", slots);
    }

    fn tree_at(
        &mut self,
        tx: &rusqlite::Connection,
        obj: &str,
        prefix: &str,
        slots: &[(String, String)],
    ) {
        let mut firsts: Vec<&str> = Vec::new();
        for (path, _) in slots {
            let first = path.split('/').next().unwrap();
            if !firsts.contains(&first) {
                firsts.push(first);
            }
        }
        for first in firsts {
            let full = if prefix.is_empty() {
                first.to_owned()
            } else {
                format!("{prefix}/{first}")
            };
            if let Some((_, v)) = slots.iter().find(|(p, _)| p == first) {
                self.string(tx, obj, &full, v);
                continue;
            }
            self.next += 1;
            let frame = format!("fa{:030x}", self.next);
            self.insert(tx, obj, &full, 9, None, Some(&frame), None, None);
            let children: Vec<(String, String)> = slots
                .iter()
                .filter_map(|(p, v)| {
                    p.strip_prefix(first)
                        .and_then(|r| r.strip_prefix('/'))
                        .map(|r| (r.to_owned(), v.clone()))
                })
                .collect();
            self.tree_at(tx, &frame, &full, &children);
        }
    }
}

/// GnuCash 5's SQLite tables, with GnuCash's column names.
const SQL_SCHEMA: &str = "
CREATE TABLE versions (table_name text(50) PRIMARY KEY NOT NULL, table_version integer NOT NULL);
CREATE TABLE gnclock (hostname varchar(255), pid int);
CREATE TABLE books (guid text(32) PRIMARY KEY NOT NULL, root_account_guid text(32) NOT NULL, root_template_guid text(32) NOT NULL);
CREATE TABLE commodities (guid text(32) PRIMARY KEY NOT NULL, namespace text(2048) NOT NULL, mnemonic text(2048) NOT NULL, fullname text(2048), cusip text(2048), fraction integer NOT NULL, quote_flag integer NOT NULL, quote_source text(2048), quote_tz text(2048));
CREATE TABLE accounts (guid text(32) PRIMARY KEY NOT NULL, name text(2048) NOT NULL, account_type text(2048) NOT NULL, commodity_guid text(32), commodity_scu integer NOT NULL, non_std_scu integer NOT NULL, parent_guid text(32), code text(2048), description text(2048), hidden integer, placeholder integer);
CREATE TABLE transactions (guid text(32) PRIMARY KEY NOT NULL, currency_guid text(32) NOT NULL, num text(2048) NOT NULL, post_date text(19), enter_date text(19), description text(2048));
CREATE TABLE splits (guid text(32) PRIMARY KEY NOT NULL, tx_guid text(32) NOT NULL, account_guid text(32) NOT NULL, memo text(2048) NOT NULL, action text(2048) NOT NULL, reconcile_state text(1) NOT NULL, reconcile_date text(19), value_num bigint NOT NULL, value_denom bigint NOT NULL, quantity_num bigint NOT NULL, quantity_denom bigint NOT NULL, lot_guid text(32));
CREATE TABLE prices (guid text(32) PRIMARY KEY NOT NULL, commodity_guid text(32) NOT NULL, currency_guid text(32) NOT NULL, date text(19) NOT NULL, source text(2048), type text(2048), value_num bigint NOT NULL, value_denom bigint NOT NULL);
CREATE TABLE slots (id integer PRIMARY KEY AUTOINCREMENT NOT NULL, obj_guid text(32) NOT NULL, name text(4096) NOT NULL, slot_type integer NOT NULL, int64_val bigint, string_val text(4096), double_val float8, timespec_val text(19), guid_val text(32), numeric_val_num bigint, numeric_val_denom bigint, gdate_val text(8));
CREATE TABLE schedxactions (guid text(32) PRIMARY KEY NOT NULL, name text(2048), enabled integer NOT NULL, start_date text(8), end_date text(8), last_occur text(8), num_occur integer NOT NULL, rem_occur integer NOT NULL, auto_create integer NOT NULL, auto_notify integer NOT NULL, adv_creation integer NOT NULL, adv_notify integer NOT NULL, instance_count integer NOT NULL, template_act_guid text(32) NOT NULL);
CREATE TABLE budgets (guid text(32) PRIMARY KEY NOT NULL, name text(2048) NOT NULL, description text(2048), num_periods integer NOT NULL);
CREATE TABLE budget_amounts (id integer PRIMARY KEY AUTOINCREMENT NOT NULL, budget_guid text(32) NOT NULL, account_guid text(32) NOT NULL, period_num integer NOT NULL, amount_num bigint NOT NULL, amount_denom bigint NOT NULL);
CREATE TABLE customers (guid text(32) PRIMARY KEY NOT NULL, name text(2048) NOT NULL, id text(2048) NOT NULL, notes text(2048) NOT NULL, active integer NOT NULL, discount_num bigint NOT NULL, discount_denom bigint NOT NULL, credit_num bigint NOT NULL, credit_denom bigint NOT NULL, currency text(32) NOT NULL, tax_override integer NOT NULL);
CREATE TABLE vendors (guid text(32) PRIMARY KEY NOT NULL, name text(2048) NOT NULL, id text(2048) NOT NULL, notes text(2048) NOT NULL, currency text(32) NOT NULL, active integer NOT NULL, tax_override integer NOT NULL);
CREATE TABLE employees (guid text(32) PRIMARY KEY NOT NULL, username text(2048) NOT NULL, id text(2048) NOT NULL);
CREATE TABLE jobs (guid text(32) PRIMARY KEY NOT NULL, id text(2048) NOT NULL, name text(2048) NOT NULL);
CREATE TABLE invoices (guid text(32) PRIMARY KEY NOT NULL, id text(2048) NOT NULL, date_opened text(19), notes text(2048) NOT NULL, active integer NOT NULL, currency text(32) NOT NULL);
CREATE TABLE billterms (guid text(32) PRIMARY KEY NOT NULL, name text(2048) NOT NULL);
CREATE TABLE taxtables (guid text(32) PRIMARY KEY NOT NULL, name text(50) NOT NULL);
CREATE TABLE lots (guid text(32) PRIMARY KEY NOT NULL, account_guid text(32), is_closed integer NOT NULL);
CREATE TABLE recurrences (id integer PRIMARY KEY AUTOINCREMENT NOT NULL, obj_guid text(32) NOT NULL, recurrence_mult integer NOT NULL, recurrence_period_type text(2048) NOT NULL, recurrence_period_start text(8) NOT NULL, recurrence_weekend_adjust text(2048) NOT NULL);
";

// ---------------------------------------------------------------- checking helpers

#[allow(unused_imports)]
pub use check_helpers::*;

mod check_helpers {
    use super::GncFixture;
    use jiff::Timestamp;
    use kuducash_app::import::{
        Adjustment, AdjustmentKind, CheckOutcome, ForeignBookReader, ImportEnv, ImportJob,
        ImportReport, ImportTexts, ImportedBook, Problem,
    };
    use kuducash_app::{Clock, RandomIds};
    use kuducash_domain::account::Account;
    use kuducash_domain::money::Commodity;
    use kuducash_import_gnucash::GnucashReader;

    /// The import's clock: 2026-12-01 12:00:00 UTC.
    pub struct FixedClock;

    pub const NOW: Timestamp = Timestamp::constant(1_796_126_400, 0);

    impl Clock for FixedClock {
        fn now(&self) -> Timestamp {
            NOW
        }
    }

    pub fn env() -> ImportEnv<'static> {
        ImportEnv {
            clock: &FixedClock,
            ids: &RandomIds,
            texts: ImportTexts::english(),
        }
    }

    /// Writes the fixture as uncompressed XML and checks it.
    pub fn check(f: &GncFixture) -> CheckOutcome {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Household.gnucash");
        f.write_xml(&path, false);
        GnucashReader
            .check(&path, "Household.gnucash", &env(), &ImportJob::new())
            .unwrap()
    }

    pub fn ready(f: &GncFixture) -> Box<ImportedBook> {
        match check(f) {
            CheckOutcome::Ready(book) => book,
            CheckOutcome::Blocked { problems, .. } => panic!(
                "expected ready, got problems {:?}",
                problems.iter().map(|p| p.kind.code()).collect::<Vec<_>>()
            ),
        }
    }

    pub fn blocked(f: &GncFixture) -> (Vec<Problem>, ImportReport) {
        match check(f) {
            CheckOutcome::Ready(_) => panic!("expected blocked"),
            CheckOutcome::Blocked { problems, report } => (problems, *report),
        }
    }

    /// The imported account with this (unique) name.
    pub fn acct<'a>(b: &'a ImportedBook, name: &str) -> &'a Account {
        let found: Vec<&Account> = b
            .accounts
            .iter()
            .filter(|a| a.name.as_str() == name)
            .collect();
        assert_eq!(found.len(), 1, "accounts named {name}");
        found[0]
    }

    pub fn commodity_of<'a>(b: &'a ImportedBook, a: &Account) -> &'a Commodity {
        b.commodities
            .iter()
            .find(|c| c.id() == a.commodity)
            .unwrap()
    }

    pub fn adjustments(b: &ImportReport, kind: AdjustmentKind) -> Vec<&Adjustment> {
        b.adjustments.iter().filter(|a| a.kind == kind).collect()
    }

    pub fn path(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }
}
