//! Host errors as a script sees them. mlua raises a host function's error as an opaque
//! value; `convert` turns it into a message string with the position of the script line
//! that made the call, as Luau does for the script's own `error("...")`.
//!
//! Every error a script's `pcall` or `xpcall` catches passes through here, so this is also
//! where a memory error is recorded as a hit limit (see `limits`).

use mlua::{Error, Lua, Result, Value};

use crate::limits;

/// A host error as `provider:LINE: message` (or just the message when no script frame is
/// known); any other value unchanged.
pub(crate) fn convert(lua: &Lua, error: Value) -> Result<Value> {
    let Value::Error(error) = &error else {
        if let Value::String(message) = &error {
            limits::note_message(lua, &message.as_bytes());
        }
        return Ok(error);
    };
    limits::note_error(lua, error);
    let (message, line) = describe(error);
    let text = match line {
        Some(line) => format!("provider:{line}: {message}"),
        None => message,
    };
    Ok(Value::String(lua.create_string(text)?))
}

/// The message of an error and the line of the innermost script frame of its traceback.
fn describe(error: &Error) -> (String, Option<u32>) {
    match error {
        Error::CallbackError { traceback, cause } => {
            let (message, inner_line) = describe(cause);
            (message, inner_line.or_else(|| line_of(traceback)))
        }
        Error::RuntimeError(message) => (message.clone(), None),
        other => (other.to_string(), None),
    }
}

/// The line of the first `provider:N:` frame of a traceback.
fn line_of(traceback: &str) -> Option<u32> {
    let rest = &traceback[traceback.find("provider:")? + "provider:".len()..];
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    rest[..digits].parse().ok()
}
