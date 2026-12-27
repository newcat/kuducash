//! `json.decode` and `json.encode` (DOM-PRICE-PROVIDER 5.3, 5.4).
//!
//! Decoding reads one level at a time through serde_json's `RawValue`, so that every number
//! keeps its exact text for `rust_decimal`; a number a decimal can't hold exactly stays
//! that text. The walk counts nesting itself. Encoding writes decimals as `RawValue`s of
//! their canonical text.

use std::collections::HashMap;

use mlua::{Error, LightUserData, Lua, Result, Table, Value};
use serde::ser::{SerializeMap, Serializer};
use serde_json::value::RawValue;

use crate::decimal::{LuaDecimal, from_json_number};
use crate::limits;

/// The deepest nesting `decode` and `encode` accept.
const MAX_DEPTH: usize = 128;
/// 2^53, the integers a double holds exactly.
const MAX_EXACT_INTEGER: i64 = 1 << 53;
/// The most text `encode` writes, in bytes. The tree `encode` builds lives outside the
/// VM's memory limit, so its size is bounded here: every value counts at least one byte,
/// strings and keys their length, before anything is copied. A table referred to twice
/// is counted twice, so a tower of shared subtables can't make it walk forever.
const MAX_ENCODE_BYTES: usize = 1024 * 1024;
const TOO_LARGE: &str = "This value is too large to encode as JSON.";

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::runtime(message.into()))
}

/// A serde_json error as a script error. It names the position and the kind of problem,
/// and never quotes the input.
fn syntax_error(error: &serde_json::Error) -> Error {
    let what = match error.classify() {
        serde_json::error::Category::Eof => "the text ends too early",
        serde_json::error::Category::Syntax => "unexpected text",
        serde_json::error::Category::Data | serde_json::error::Category::Io => "unexpected value",
    };
    Error::runtime(format!(
        "Invalid JSON at line {}, column {}: {what}.",
        error.line(),
        error.column()
    ))
}

/// The sentinel `json.null`.
fn null() -> Value {
    Value::LightUserData(LightUserData(std::ptr::null_mut()))
}

pub(crate) fn decode(lua: &Lua, text: &str) -> Result<Value> {
    let root: &RawValue = serde_json::from_str(text).map_err(|e| syntax_error(&e))?;
    decode_value(lua, root, 0)
}

fn decode_value(lua: &Lua, raw: &RawValue, depth: usize) -> Result<Value> {
    let text = raw.get();
    match text.as_bytes().first() {
        Some(b'{') => {
            let entries = nested(depth, || {
                serde_json::from_str::<HashMap<String, &RawValue>>(text)
            })?;
            let table = lua.create_table_with_capacity(0, entries.len())?;
            for (key, value) in entries {
                table.raw_set(key, decode_value(lua, value, depth + 1)?)?;
            }
            Ok(Value::Table(table))
        }
        Some(b'[') => {
            let items = nested(depth, || serde_json::from_str::<Vec<&RawValue>>(text))?;
            let table = lua.create_table_with_capacity(items.len(), 0)?;
            for (index, item) in items.into_iter().enumerate() {
                table.raw_set(index + 1, decode_value(lua, item, depth + 1)?)?;
            }
            Ok(Value::Table(table))
        }
        Some(b'"') => {
            let string: String = serde_json::from_str(text).map_err(|e| syntax_error(&e))?;
            Ok(Value::String(lua.create_string(string)?))
        }
        _ => match text {
            "true" => Ok(Value::Boolean(true)),
            "false" => Ok(Value::Boolean(false)),
            "null" => Ok(null()),
            number => match from_json_number(number) {
                Some(d) => Ok(Value::UserData(lua.create_userdata(LuaDecimal(d))?)),
                // Sources send fields nobody reads with more digits than a decimal holds.
                // The text keeps such a number exact without failing the whole answer.
                None => Ok(Value::String(lua.create_string(number)?)),
            },
        },
    }
}

/// Reads one container level, once the depth is known to be within bounds.
fn nested<T>(depth: usize, read: impl FnOnce() -> serde_json::Result<T>) -> Result<T> {
    if depth >= MAX_DEPTH {
        return fail("This JSON is nested too deeply.");
    }
    read().map_err(|e| syntax_error(&e))
}

/// A value on its way out as JSON.
#[derive(serde::Serialize)]
#[serde(untagged)]
enum Json {
    Null(()),
    Bool(bool),
    Integer(i64),
    Decimal(Box<RawValue>),
    Text(String),
    Array(Vec<Json>),
    #[serde(serialize_with = "serialize_entries")]
    Object(Vec<(String, Json)>),
}

fn serialize_entries<S: Serializer>(
    entries: &[(String, Json)],
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(Some(entries.len()))?;
    for (key, value) in entries {
        map.serialize_entry(key, value)?;
    }
    map.end()
}

pub(crate) fn encode(value: &Value) -> Result<String> {
    let mut budget = MAX_ENCODE_BYTES;
    let json = to_json(value, 0, &mut budget)?;
    let text = serde_json::to_string(&json)
        .map_err(|e| Error::runtime(format!("Can't encode this as JSON: {e}")))?;
    // Escapes can make the text longer than what was counted.
    if text.len() > MAX_ENCODE_BYTES {
        return fail(TOO_LARGE);
    }
    Ok(text)
}

/// Takes `bytes` from what's left of the output budget.
fn spend(budget: &mut usize, bytes: usize) -> Result<()> {
    *budget = budget
        .checked_sub(bytes)
        .ok_or_else(|| Error::runtime(TOO_LARGE))?;
    Ok(())
}

/// A string's text, once it is known to fit the budget.
fn utf8_text(s: &mlua::LuaString, budget: &mut usize, what: &str) -> Result<String> {
    spend(budget, s.as_bytes().len())?;
    Ok(s.to_str()
        .map_err(|_| Error::runtime(format!("JSON {what} must be valid UTF-8.")))?
        .to_owned())
}

fn to_json(value: &Value, depth: usize, budget: &mut usize) -> Result<Json> {
    spend(budget, 1)?;
    Ok(match value {
        Value::Nil => Json::Null(()),
        Value::LightUserData(ud) if ud.0.is_null() => Json::Null(()),
        Value::Boolean(b) => Json::Bool(*b),
        Value::Integer(i) => integer_json(*i)?,
        Value::Number(n) => {
            if n.fract() != 0.0 || n.abs() > MAX_EXACT_INTEGER as f64 {
                return fail("Use decimal(...) for fractional numbers.");
            }
            #[allow(clippy::cast_possible_truncation)]
            integer_json(*n as i64)?
        }
        Value::String(s) => Json::Text(utf8_text(s, budget, "strings")?),
        Value::UserData(ud) => match ud.borrow::<LuaDecimal>() {
            Ok(d) => {
                let text = d.0.normalize().to_string();
                Json::Decimal(RawValue::from_string(text).map_err(|e| syntax_error(&e))?)
            }
            Err(_) => return fail("Can't encode a userdata as JSON."),
        },
        Value::Table(table) => table_json(table, depth, budget)?,
        other => return fail(format!("Can't encode a {} as JSON.", other.type_name())),
    })
}

fn integer_json(n: i64) -> Result<Json> {
    if n.abs() > MAX_EXACT_INTEGER {
        return fail("Use decimal(...) for fractional numbers.");
    }
    Ok(Json::Integer(n))
}

/// A table with the keys 1..n is an array; any other (an empty one too) is an object.
/// Object keys must be strings or integers. Integer keys come first, in numeric order,
/// then string keys in byte order.
fn table_json(table: &Table, depth: usize, budget: &mut usize) -> Result<Json> {
    if depth >= MAX_DEPTH {
        return fail("This value is nested too deeply, or refers to itself.");
    }
    let mut integers: Vec<(i64, Json)> = Vec::new();
    let mut strings: Vec<(String, Json)> = Vec::new();
    for pair in table.pairs::<Value, Value>() {
        let (key, value) = pair?;
        match key {
            Value::Integer(i) => integers.push((i, to_json(&value, depth + 1, budget)?)),
            Value::Number(n) if n.fract() == 0.0 && n.abs() <= MAX_EXACT_INTEGER as f64 => {
                #[allow(clippy::cast_possible_truncation)]
                integers.push((n as i64, to_json(&value, depth + 1, budget)?));
            }
            Value::String(s) => {
                let key = utf8_text(&s, budget, "keys")?;
                strings.push((key, to_json(&value, depth + 1, budget)?));
            }
            _ => return fail("JSON object keys must be strings or whole numbers."),
        }
    }
    integers.sort_by_key(|(key, _)| *key);
    strings.sort_by(|(a, _), (b, _)| a.cmp(b));
    let is_array = strings.is_empty()
        && !integers.is_empty()
        && integers
            .iter()
            .zip(1..)
            .all(|((key, _), expected)| *key == expected);
    if is_array {
        return Ok(Json::Array(
            integers.into_iter().map(|(_, value)| value).collect(),
        ));
    }
    let mut entries: Vec<(String, Json)> = integers
        .into_iter()
        .map(|(key, value)| (key.to_string(), value))
        .collect();
    entries.append(&mut strings);
    Ok(Json::Object(entries))
}

/// Installs the `json` table: `decode`, `encode` and `null`.
pub(crate) fn install(lua: &Lua) -> Result<()> {
    let json = lua.create_table()?;
    json.set(
        "decode",
        lua.create_function(|lua, text: String| {
            limits::check(lua)?;
            decode(lua, &text)
        })?,
    )?;
    json.set(
        "encode",
        lua.create_function(|lua, value: Value| {
            limits::check(lua)?;
            encode(&value)
        })?,
    )?;
    json.set("null", null())?;
    json.set_readonly(true);
    lua.globals().set("json", json)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lua() -> Lua {
        Lua::new()
    }

    #[test]
    fn decode_keeps_number_text_and_nesting() {
        let lua = lua();
        let v = decode(&lua, r#"{"a":[1.50,{"b":null}],"c":"x\u00e4"}"#).unwrap();
        let Value::Table(t) = v else { panic!() };
        let c: String = t.get("c").unwrap();
        assert_eq!(c, "xä");
        let a: Table = t.get("a").unwrap();
        let first: mlua::AnyUserData = a.get(1).unwrap();
        assert_eq!(first.borrow::<LuaDecimal>().unwrap().0.to_string(), "1.50");
    }

    #[test]
    fn decode_errors_name_the_position_and_not_the_input() {
        let lua = lua();
        let e = decode(&lua, "{\n  \"secret\": tru }")
            .unwrap_err()
            .to_string();
        assert!(e.contains("Invalid JSON at line 2"), "{e}");
        assert!(!e.contains("secret") && !e.contains("tru "), "{e}");
    }

    #[test]
    fn depth_limit_applies_to_balanced_and_unbalanced_text() {
        let lua = lua();
        let balanced = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        assert!(decode(&lua, &balanced).is_err());
        assert!(decode(&lua, &"[".repeat(100_000)).is_err());
        let ok = format!("{}{}", "[".repeat(128), "]".repeat(128));
        assert!(decode(&lua, &ok).is_ok());
        let too_deep = format!("{}{}", "[".repeat(129), "]".repeat(129));
        assert!(decode(&lua, &too_deep).is_err());
    }
}
