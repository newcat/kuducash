//! The script contract (DOM-PRICE-PROVIDER 3): the `commodity` and `request` tables, the
//! result table read into a `RawResult`, and Luau errors mapped to `ScriptEnd`.

use kuducash_app::price_run::ports::{ScriptEnd, ScriptJob};
use kuducash_domain::price_provider::{RawPrice, RawResult};
use mlua::{Lua, Result, Table, Value};

use crate::decimal::LuaDecimal;
use crate::http::NetworkFailures;

/// The longest error message, in characters (DOM-PRICE-PROVIDER 3.5).
const MAX_MESSAGE_CHARS: usize = 500;

/// The chunk name, so that error positions read `provider:7:`.
pub(crate) const CHUNK_NAME: &str = "=provider";

/// Builds the read-only `commodity` table.
pub(crate) fn commodity_table(lua: &Lua, job: &ScriptJob<'_>) -> Result<Table> {
    let c = &job.commodity;
    let params = lua.create_table()?;
    for (key, value) in &c.params {
        params.set(key.as_str(), value.as_str())?;
    }
    params.set_readonly(true);
    let table = lua.create_table()?;
    table.set("namespace", c.namespace.as_str())?;
    table.set("symbol", c.symbol.as_str())?;
    table.set("name", c.name.as_str())?;
    if let Some(isin) = &c.isin {
        table.set("isin", isin.as_str())?;
    }
    table.set("params", params)?;
    table.set_readonly(true);
    Ok(table)
}

/// Builds the read-only `request` table.
pub(crate) fn request_table(lua: &Lua, job: &ScriptJob<'_>) -> Result<Table> {
    let table = lua.create_table()?;
    table.set("currency", job.currency.as_str())?;
    table.set("date", job.date.to_string())?;
    table.set_readonly(true);
    Ok(table)
}

/// Reads what `fetch` returned. A result that isn't a table reads as one without fields,
/// which fails validation as a missing price.
pub(crate) fn read_result(value: &Value) -> RawResult {
    let Value::Table(table) = value else {
        return RawResult::default();
    };
    let price = match table.raw_get::<Value>("price") {
        Ok(Value::Nil) | Err(_) => RawPrice::Missing,
        Ok(Value::String(s)) => RawPrice::Text(s.to_string_lossy()),
        Ok(Value::UserData(ud)) => match ud.borrow::<LuaDecimal>() {
            Ok(d) => RawPrice::Decimal(d.0),
            Err(_) => RawPrice::Other("userdata"),
        },
        Ok(Value::Integer(_) | Value::Number(_)) => RawPrice::Number,
        Ok(other) => RawPrice::Other(other.type_name()),
    };
    let (currency, currency_wrong_type) = string_field(table, "currency");
    let (date, date_wrong_type) = string_field(table, "date");
    RawResult {
        price,
        currency,
        currency_wrong_type,
        date,
        date_wrong_type,
    }
}

/// A string field: its text, or `None` with a flag when it was present but not a string.
fn string_field(table: &Table, name: &str) -> (Option<String>, bool) {
    match table.raw_get::<Value>(name) {
        Ok(Value::Nil) | Err(_) => (None, false),
        Ok(Value::String(s)) => (Some(s.to_string_lossy()), false),
        Ok(_) => (None, true),
    }
}

/// The error a script raised: a string with its position, or the type of any other value.
pub(crate) enum Raised {
    Text(String),
    Other(String),
}

/// Maps a raised value to `ScriptError`, or to `NetworkError` for a network failure the
/// script didn't catch. `line` is that of the innermost script frame, and absent when Luau
/// gave no position.
pub(crate) fn script_error(lua: &Lua, raised: &Raised) -> ScriptEnd {
    match raised {
        Raised::Text(text) => {
            let (line, message) = split_position(text);
            let network_host = lua
                .app_data_ref::<NetworkFailures>()
                .and_then(|failures| failures.host_of(message).map(str::to_owned));
            if let Some(host) = network_host {
                return ScriptEnd::NetworkError {
                    host,
                    reason: truncate(message),
                };
            }
            ScriptEnd::ScriptError {
                message: truncate(message),
                line,
            }
        }
        Raised::Other(type_name) => ScriptEnd::ScriptError {
            message: format!("(an error value of type {type_name})"),
            line: None,
        },
    }
}

/// A script error with no position.
pub(crate) fn plain_error(message: &str) -> ScriptEnd {
    ScriptEnd::ScriptError {
        message: truncate(message),
        line: None,
    }
}

/// Splits `provider:7: text` into the line and the text.
pub(crate) fn split_position(text: &str) -> (Option<u32>, &str) {
    let Some(rest) = text.strip_prefix("provider:") else {
        return (None, text);
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    match (
        rest[..digits].parse::<u32>(),
        rest[digits..].strip_prefix(": "),
    ) {
        (Ok(line), Some(message)) => (Some(line), message),
        _ => (None, text),
    }
}

/// Cuts a message to 500 characters, never inside a UTF-8 sequence.
fn truncate(message: &str) -> String {
    message.chars().take(MAX_MESSAGE_CHARS).collect()
}
