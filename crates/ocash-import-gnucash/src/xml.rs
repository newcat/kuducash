//! Reading a GnuCash XML book (`gnc-v2`) into the raw model (FEAT-IMPORT-GNUCASH 3).
//!
//! The reader streams the file. Each top-level object (commodity, account, transaction,
//! price) is collected into a small element tree and converted on its own, so memory
//! grows with the book's data, not with the file's markup. A DTD, an entity other than
//! XML's five, or nesting deeper than 64 levels makes the file unreadable; nothing is
//! ever fetched (11.3).

use std::io::{BufRead, Read};

use ocash_app::import::{ImportError, ImportJob};
use quick_xml::Reader;
use quick_xml::events::Event;

use crate::raw::{
    GncAccount, GncBook, GncCommodity, GncPrice, GncSplit, GncTransaction, Rational,
    is_currency_namespace, parse_timestamp,
};
use crate::slots::{self, Slot, SlotValue};

const MAX_DEPTH: usize = 64;
/// How many events pass between two checks of the cancel flag.
const CANCEL_EVERY: u32 = 1024;

const BUSINESS: &[&str] = &[
    "gnc:GncCustomer",
    "gnc:GncVendor",
    "gnc:GncEmployee",
    "gnc:GncJob",
    "gnc:GncInvoice",
    "gnc:GncBillTerm",
    "gnc:GncTaxTable",
];

/// Reads a whole GnuCash XML book. Progress is the number of bytes read.
pub fn read_xml(r: impl BufRead, job: &ImportJob) -> Result<GncBook, ImportError> {
    let mut reader = Reader::from_reader(Progress { inner: r, job });
    let config = reader.config_mut();
    config.trim_text(false);
    config.check_end_names = true;
    config.expand_empty_elements = true;
    let mut parser = Parser {
        reader,
        buf: Vec::new(),
        depth: 0,
        events: 0,
        job,
    };
    let mut book = GncBook::default();
    parser.document(&mut book)?;
    book.sort();
    Ok(book)
}

/// Counts consumed bytes as progress.
struct Progress<'a, R> {
    inner: R,
    job: &'a ImportJob,
}

impl<R: BufRead> Read for Progress<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.job.advance(n as u64);
        Ok(n)
    }
}

impl<R: BufRead> BufRead for Progress<'_, R> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        self.inner.fill_buf()
    }

    fn consume(&mut self, amt: usize) {
        self.job.advance(amt as u64);
        self.inner.consume(amt);
    }
}

enum Ev {
    Start { name: String, ty: Option<String> },
    End,
    Text(String),
    Eof,
}

/// One element with its text and children.
#[derive(Default)]
struct Node {
    name: String,
    ty: Option<String>,
    text: String,
    children: Vec<Node>,
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    fn text_of(&self, name: &str) -> Option<&str> {
        self.child(name).map(|c| c.text.as_str())
    }

    fn string(&self, name: &str) -> String {
        self.text_of(name).unwrap_or_default().to_owned()
    }

    fn required(&self, name: &str) -> Result<String, ImportError> {
        self.text_of(name)
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty())
            .ok_or(ImportError::Unreadable)
    }

    /// A `(space, id)` commodity reference under `name`.
    fn commodity(&self, name: &str) -> Result<(String, String), ImportError> {
        let c = self.child(name).ok_or(ImportError::Unreadable)?;
        Ok((c.required("cmdty:space")?, c.required("cmdty:id")?))
    }

    /// The timestamp in `<name><ts:date>`; `Ok(None)` when absent, unreadable when
    /// malformed.
    fn timestamp(&self, name: &str) -> Result<Option<jiff::Timestamp>, ImportError> {
        match self.child(name).and_then(|c| c.text_of("ts:date")) {
            None => Ok(None),
            Some(t) if t.trim().is_empty() => Ok(None),
            Some(t) => match parse_timestamp(t) {
                Some(ts) => Ok(Some(ts)),
                // The Unix epoch is GnuCash's "not set".
                None if t.trim().starts_with("1970-01-01 00:00:00") => Ok(None),
                None => Err(ImportError::Unreadable),
            },
        }
    }

    fn rational(&self, name: &str) -> Result<Rational, ImportError> {
        Rational::parse(self.text_of(name).ok_or(ImportError::Unreadable)?)
            .ok_or(ImportError::Unreadable)
    }

    /// The slots under `name`, flattened.
    fn slots(&self, name: &str) -> Vec<Slot> {
        let mut out = Vec::new();
        if let Some(s) = self.child(name) {
            flatten_slots(s, "", &mut out);
        }
        out
    }
}

fn flatten_slots(frame: &Node, prefix: &str, out: &mut Vec<Slot>) {
    for slot in frame.children.iter().filter(|c| c.name == "slot") {
        let Some(key) = slot.text_of("slot:key") else {
            continue;
        };
        let Some(value) = slot.child("slot:value") else {
            continue;
        };
        let path = if prefix.is_empty() {
            key.to_owned()
        } else {
            format!("{prefix}/{key}")
        };
        let parsed = match value.ty.as_deref() {
            Some("string") => SlotValue::Str(value.text.clone()),
            Some("numeric") => {
                Rational::parse(&value.text).map_or(SlotValue::Other, SlotValue::Numeric)
            }
            Some("frame") => SlotValue::Frame,
            _ => SlotValue::Other,
        };
        let is_frame = parsed == SlotValue::Frame;
        out.push(Slot {
            path: path.clone(),
            value: parsed,
        });
        if is_frame {
            flatten_slots(value, &path, out);
        }
    }
}

struct Parser<'a, R: BufRead> {
    reader: Reader<Progress<'a, R>>,
    buf: Vec<u8>,
    depth: usize,
    events: u32,
    job: &'a ImportJob,
}

fn xml_error(e: &quick_xml::Error) -> ImportError {
    match e {
        quick_xml::Error::Io(io) => ImportError::from_io(io),
        _ => ImportError::Unreadable,
    }
}

impl<R: BufRead> Parser<'_, R> {
    fn next(&mut self) -> Result<Ev, ImportError> {
        loop {
            if self.events.is_multiple_of(CANCEL_EVERY) && self.job.cancel_flag().is_cancelled() {
                return Err(ImportError::Cancelled);
            }
            self.events = self.events.wrapping_add(1);
            self.buf.clear();
            let event = self
                .reader
                .read_event_into(&mut self.buf)
                .map_err(|e| xml_error(&e))?;
            return Ok(match event {
                Event::Start(e) => {
                    self.depth += 1;
                    if self.depth > MAX_DEPTH {
                        return Err(ImportError::Unreadable);
                    }
                    let name: String = e.name().as_ref().to_owned();
                    let ty = e
                        .try_get_attribute("type")
                        .map_err(|_| ImportError::Unreadable)?
                        .map(|a| a.value.into_owned());
                    Ev::Start { name, ty }
                }
                Event::End(_) => {
                    self.depth = self.depth.saturating_sub(1);
                    Ev::End
                }
                Event::Text(t) => Ev::Text(t.xml10_content().into_owned()),
                Event::CData(c) => Ev::Text(c.into_inner().into_owned()),
                Event::GeneralRef(r) => {
                    let ch = if r.is_char_ref() {
                        r.resolve_char_ref()
                            .ok()
                            .flatten()
                            .ok_or(ImportError::Unreadable)?
                    } else {
                        match r.xml10_content().as_ref() {
                            "amp" => '&',
                            "lt" => '<',
                            "gt" => '>',
                            "quot" => '"',
                            "apos" => '\'',
                            // Any other entity would need a DTD, which is refused.
                            _ => return Err(ImportError::Unreadable),
                        }
                    };
                    Ev::Text(ch.to_string())
                }
                Event::DocType(_) => return Err(ImportError::Unreadable),
                Event::Empty(_) => return Err(ImportError::Unreadable),
                Event::Comment(_) | Event::Decl(_) | Event::PI(_) => continue,
                Event::Eof => Ev::Eof,
            });
        }
    }

    /// Reads the rest of an element whose start was just read.
    fn node(&mut self, name: String, ty: Option<String>) -> Result<Node, ImportError> {
        let mut node = Node {
            name,
            ty,
            ..Node::default()
        };
        loop {
            match self.next()? {
                Ev::Start { name, ty } => {
                    let child = self.node(name, ty)?;
                    node.children.push(child);
                }
                Ev::End => return Ok(node),
                Ev::Text(t) => node.text.push_str(&t),
                Ev::Eof => return Err(ImportError::Unreadable),
            }
        }
    }

    /// Skips the rest of an element whose start was just read.
    fn skip(&mut self) -> Result<(), ImportError> {
        let mut open = 1_usize;
        while open > 0 {
            match self.next()? {
                Ev::Start { .. } => open += 1,
                Ev::End => open -= 1,
                Ev::Text(_) => {}
                Ev::Eof => return Err(ImportError::Unreadable),
            }
        }
        Ok(())
    }

    fn document(&mut self, book: &mut GncBook) -> Result<(), ImportError> {
        // The root element.
        loop {
            match self.next()? {
                Ev::Start { name, .. } if name == "gnc-v2" => break,
                Ev::Start { .. } => return Err(ImportError::NotAGnucashBook),
                Ev::Text(t) if t.trim().is_empty() => {}
                _ => return Err(ImportError::Unreadable),
            }
        }
        let mut books = 0;
        loop {
            match self.next()? {
                Ev::Start { name, .. } if name == "gnc:book" => {
                    books += 1;
                    if books > 1 {
                        return Err(ImportError::Unreadable);
                    }
                    self.book(book)?;
                }
                Ev::Start { .. } => self.skip()?,
                Ev::End => break,
                Ev::Text(_) => {}
                Ev::Eof => return Err(ImportError::Unreadable),
            }
        }
        // Only comments and whitespace may follow the root element.
        loop {
            match self.next()? {
                Ev::Eof => break,
                Ev::Text(t) if t.trim().is_empty() => {}
                _ => return Err(ImportError::Unreadable),
            }
        }
        if books == 1 {
            Ok(())
        } else {
            Err(ImportError::Unreadable)
        }
    }

    fn book(&mut self, book: &mut GncBook) -> Result<(), ImportError> {
        loop {
            let (name, ty) = match self.next()? {
                Ev::Start { name, ty } => (name, ty),
                Ev::End => return Ok(()),
                Ev::Text(_) => continue,
                Ev::Eof => return Err(ImportError::Unreadable),
            };
            match name.as_str() {
                "book:slots" => {
                    let node = self.node(name, ty)?;
                    let mut flat = Vec::new();
                    flatten_slots(&node, "", &mut flat);
                    let (split_action, options, reports) = slots::book_flags(&flat);
                    book.split_action_as_number = split_action;
                    book.not_imported.book_options = u64::from(options);
                    book.not_imported.report_settings = u64::from(reports);
                }
                "gnc:commodity" => {
                    let node = self.node(name, ty)?;
                    if let Some(c) = commodity(&node)? {
                        book.commodities.push(c);
                    }
                }
                "gnc:account" => {
                    let node = self.node(name, ty)?;
                    let account = account(&node, book)?;
                    if account.kind == "ROOT" && book.root.is_none() {
                        book.root = Some(account.guid.clone());
                    }
                    book.accounts.push(account);
                }
                "gnc:transaction" => {
                    let node = self.node(name, ty)?;
                    book.transactions.push(transaction(&node)?);
                }
                "gnc:pricedb" => self.pricedb(book)?,
                "gnc:template-transactions" => self.templates(book)?,
                "gnc:schedxaction" => {
                    self.skip()?;
                    book.not_imported.scheduled += 1;
                }
                "gnc:budget" => {
                    self.skip()?;
                    book.not_imported.budgets += 1;
                }
                n if BUSINESS.contains(&n) => {
                    self.skip()?;
                    book.not_imported.business += 1;
                }
                _ => self.skip()?,
            }
        }
    }

    fn pricedb(&mut self, book: &mut GncBook) -> Result<(), ImportError> {
        loop {
            match self.next()? {
                Ev::Start { name, ty } if name == "price" => {
                    let node = self.node(name, ty)?;
                    book.prices.push(price(&node)?);
                }
                Ev::Start { .. } => self.skip()?,
                Ev::End => return Ok(()),
                Ev::Text(_) => {}
                Ev::Eof => return Err(ImportError::Unreadable),
            }
        }
    }

    /// The template accounts of scheduled transactions are kept, so the mapping can drop
    /// their subtree; the template transactions are skipped.
    fn templates(&mut self, book: &mut GncBook) -> Result<(), ImportError> {
        loop {
            match self.next()? {
                Ev::Start { name, ty } if name == "gnc:account" => {
                    let node = self.node(name, ty)?;
                    let account = account(&node, book)?;
                    if account.kind == "ROOT" && book.template_root.is_none() {
                        book.template_root = Some(account.guid.clone());
                    }
                    book.accounts.push(account);
                }
                Ev::Start { .. } => self.skip()?,
                Ev::End => return Ok(()),
                Ev::Text(_) => {}
                Ev::Eof => return Err(ImportError::Unreadable),
            }
        }
    }
}

fn commodity(node: &Node) -> Result<Option<GncCommodity>, ImportError> {
    let namespace = node.required("cmdty:space")?;
    let mnemonic = node.required("cmdty:id")?;
    if namespace == "template" {
        return Ok(None);
    }
    if is_currency_namespace(&namespace) {
        return Ok(Some(GncCommodity {
            namespace,
            mnemonic,
            fullname: String::new(),
            fraction: 0,
            quote_settings: false,
        }));
    }
    let fraction = match node.text_of("cmdty:fraction") {
        Some(t) => t.trim().parse().map_err(|_| ImportError::Unreadable)?,
        None => 1,
    };
    let non_empty = |n: &str| node.text_of(n).is_some_and(|t| !t.trim().is_empty());
    Ok(Some(GncCommodity {
        namespace,
        mnemonic,
        fullname: node.string("cmdty:name"),
        fraction,
        quote_settings: node.child("cmdty:get_quotes").is_some()
            || non_empty("cmdty:quote_source")
            || non_empty("cmdty:quote_tz"),
    }))
}

fn account(node: &Node, book: &mut GncBook) -> Result<GncAccount, ImportError> {
    let lots = node
        .child("act:lots")
        .map_or(0, |l| l.children.iter().filter(|c| c.name == "gnc:lot").count());
    book.not_imported.lots += lots as u64;
    let commodity = match node.child("act:commodity") {
        Some(_) => Some(node.commodity("act:commodity")?),
        None => None,
    };
    let parent = node
        .text_of("act:parent")
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty());
    Ok(GncAccount {
        guid: node.required("act:id")?,
        name: node.string("act:name"),
        kind: node.required("act:type")?,
        commodity,
        parent,
        code: node.string("act:code"),
        description: node.string("act:description"),
        slots: slots::account_slots(&node.slots("act:slots")),
    })
}

fn transaction(node: &Node) -> Result<GncTransaction, ImportError> {
    let flags = slots::transaction_slots(&node.slots("trn:slots"));
    let mut splits = Vec::new();
    if let Some(list) = node.child("trn:splits") {
        for s in list.children.iter().filter(|c| c.name == "trn:split") {
            splits.push(split(s)?);
        }
    }
    Ok(GncTransaction {
        guid: node.required("trn:id")?,
        currency: node.commodity("trn:currency")?,
        num: node.string("trn:num"),
        post_date: node.timestamp("trn:date-posted")?,
        entered: node.timestamp("trn:date-entered")?,
        description: node.string("trn:description"),
        notes: flags.notes,
        void_reason: flags.void_reason,
        has_link: flags.has_link,
        has_online: flags.has_online,
        splits,
    })
}

fn split(node: &Node) -> Result<GncSplit, ImportError> {
    let flags = slots::split_slots(&node.slots("split:slots"));
    let reconcile = node
        .text_of("split:reconciled-state")
        .and_then(|t| t.trim().chars().next())
        .unwrap_or('n');
    Ok(GncSplit {
        guid: node.required("split:id")?,
        account: node
            .text_of("split:account")
            .unwrap_or_default()
            .trim()
            .to_owned(),
        value: node.rational("split:value")?,
        quantity: node.rational("split:quantity")?,
        memo: node.string("split:memo"),
        action: node.string("split:action"),
        reconcile,
        reconcile_date: node.timestamp("split:reconcile-date")?,
        void_former_value: flags.void_former_value,
        void_former_amount: flags.void_former_amount,
        has_online: flags.has_online,
    })
}

fn price(node: &Node) -> Result<GncPrice, ImportError> {
    Ok(GncPrice {
        commodity: node.commodity("price:commodity")?,
        currency: node.commodity("price:currency")?,
        time: node
            .timestamp("price:time")?
            .ok_or(ImportError::Unreadable)?,
        value: node.rational("price:value")?,
    })
}
