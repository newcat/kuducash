//! The script's `log(...)` function: arguments joined by tabs, one line per call, cut at
//! 64 KiB (DOM-PRICE-PROVIDER 5.5, 4.3). The output is never written to app logs.

use std::sync::{Arc, Mutex, PoisonError};

use mlua::{Lua, MultiValue, Result, Value};

use crate::limits::{self, LIMITS};

/// The most the log keeps, in bytes.
const MAX_LOG_BYTES: usize = LIMITS.log;

/// The log of one run. Clones share the text.
#[derive(Clone, Default)]
pub(crate) struct LogBuffer(Arc<Mutex<String>>);

impl LogBuffer {
    /// Appends as much of `piece` as fits, cut at a character boundary; whatever doesn't
    /// fit is dropped, not an error. Returns whether there is room left.
    fn append(&self, piece: &str) -> bool {
        let mut text = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let room = MAX_LOG_BYTES - text.len();
        if piece.len() < room {
            text.push_str(piece);
            return true;
        }
        let mut end = room;
        while !piece.is_char_boundary(end) {
            end -= 1;
        }
        text.push_str(&piece[..end]);
        false
    }

    fn is_full(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).len() >= MAX_LOG_BYTES
    }

    pub(crate) fn take(&self) -> String {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Appends one argument. A string is appended without copying it first, so a call can't
/// make the host copy more than the log keeps. Returns whether there is room left.
fn append_value(buffer: &LogBuffer, value: &Value) -> Result<bool> {
    Ok(match value {
        Value::String(s) => buffer.append(&s.to_str()?),
        // Other values are short, or a `__tostring` result the VM's memory limit bounds.
        other => buffer.append(&other.to_string()?),
    })
}

/// Installs `log` as a global.
pub(crate) fn install(lua: &Lua, buffer: &LogBuffer) -> Result<()> {
    let buffer = buffer.clone();
    let log = lua.create_function(move |lua, args: MultiValue| {
        limits::check(lua)?;
        // The buffer isn't held while an argument is formatted: `__tostring` may log too.
        for (i, arg) in args.iter().enumerate() {
            if buffer.is_full() || (i > 0 && !buffer.append("\t")) {
                return Ok(());
            }
            if !append_value(&buffer, arg)? {
                return Ok(());
            }
        }
        buffer.append("\n");
        Ok(())
    })?;
    lua.globals().set("log", log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_cuts_at_a_character_boundary() {
        let buffer = LogBuffer::default();
        buffer.append(&"a".repeat(MAX_LOG_BYTES - 1));
        buffer.append("ää");
        let text = buffer.take();
        assert_eq!(text.len(), MAX_LOG_BYTES - 1);
    }
}
