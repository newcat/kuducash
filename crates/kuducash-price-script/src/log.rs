//! The script's `log(...)` function: arguments joined by tabs, one line per call, cut at
//! 64 KiB (DOM-PRICE-PROVIDER 5.5, 4.3). The output is never written to app logs.

use std::sync::{Arc, Mutex, PoisonError};

use mlua::{Lua, MultiValue, Result};

use crate::limits::{self, LIMITS};

/// The most the log keeps, in bytes.
const MAX_LOG_BYTES: usize = LIMITS.log;

/// The log of one run. Clones share the text.
#[derive(Clone, Default)]
pub(crate) struct LogBuffer(Arc<Mutex<String>>);

impl LogBuffer {
    fn append(&self, line: &str) {
        let mut text = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let room = MAX_LOG_BYTES - text.len();
        if line.len() <= room {
            text.push_str(line);
            return;
        }
        // Cut at a character boundary; whatever follows is dropped, not an error.
        let mut end = room;
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        text.push_str(&line[..end]);
    }

    pub(crate) fn take(&self) -> String {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Installs `log` as a global.
pub(crate) fn install(lua: &Lua, buffer: &LogBuffer) -> Result<()> {
    let buffer = buffer.clone();
    let log = lua.create_function(move |lua, args: MultiValue| {
        limits::check(lua)?;
        let mut line = String::new();
        for (i, arg) in args.iter().enumerate() {
            if i > 0 {
                line.push('\t');
            }
            line.push_str(&arg.to_string()?);
        }
        line.push('\n');
        buffer.append(&line);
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
