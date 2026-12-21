//! One run: a fresh Luau VM, the sandbox and the globals allowlist (DOM-PRICE-PROVIDER 4.1,
//! 4.2). Memory and wall-time limits and the `http` table join in Tasks 11 and 12.

use kuducash_app::price_run::ports::{ScriptEnd, ScriptJob, ScriptRun, SyntaxError};
use mlua::{Function, Lua, LuaOptions, MultiValue, StdLib, Table, Value, chunk::ChunkMode};

use crate::contract::{self, CHUNK_NAME, Raised};
use crate::log::{self, LogBuffer};

/// The base functions a script may use. Everything else in the base library is removed.
const BASE_GLOBALS: &[&str] = &[
    "assert",
    "error",
    "getmetatable",
    "ipairs",
    "next",
    "pairs",
    "pcall",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "select",
    "setmetatable",
    "tonumber",
    "tostring",
    "type",
    "typeof",
    "unpack",
    "xpcall",
    // `_G` is how a script lists its globals (AC7); DOM-PRICE-PROVIDER 4.2 doesn't name it.
    "_G",
];

/// The libraries a script may use, and the host functions installed by this crate.
const LIBRARIES: &[&str] = &["string", "table", "math", "utf8", "bit32", "buffer"];
const HOST_GLOBALS: &[&str] = &["log"];

/// Runs `f(...)` in protected mode. A string error comes back as is, with its position; any
/// other error value as a table naming its type. Unlike `Function::call`, this keeps the
/// error value (mlua turns a table into text) and adds no traceback.
const TRAMPOLINE: &str = r#"
local f = ...
local function handler(e)
  if type(e) == "string" then return e end
  return { kind = typeof(e) }
end
return function(...) return xpcall(f, handler, ...) end
"#;

fn new_lua() -> mlua::Result<Lua> {
    let libs =
        StdLib::STRING | StdLib::TABLE | StdLib::MATH | StdLib::UTF8 | StdLib::BIT | StdLib::BUFFER;
    Lua::new_with(libs, LuaOptions::new())
}

/// Removes every global that isn't allowed, then turns the sandbox on.
fn restrict(lua: &Lua) -> mlua::Result<()> {
    let globals = lua.globals();
    let mut doomed = Vec::new();
    for pair in globals.pairs::<String, Value>() {
        let (name, _) = pair?;
        let allowed = BASE_GLOBALS
            .iter()
            .chain(LIBRARIES)
            .chain(HOST_GLOBALS)
            .any(|allowed| *allowed == name);
        if !allowed {
            doomed.push(name);
        }
    }
    for name in doomed {
        globals.raw_set(name, Value::Nil)?;
    }
    lua.sandbox(true)
}

fn load(lua: &Lua, source: &str) -> mlua::Result<Function> {
    lua.load(source)
        .set_name(CHUNK_NAME)
        .set_mode(ChunkMode::Text)
        .into_function()
}

/// What calling a function in protected mode gave.
enum Called {
    Returned(Value),
    Raised(Raised),
}

fn protected(lua: &Lua, f: Function, args: MultiValue) -> mlua::Result<Called> {
    let wrap: Function = lua
        .load(TRAMPOLINE)
        .set_name("=host")
        .into_function()?
        .call(f)?;
    let (ok, value): (bool, Value) = wrap.call(args)?;
    if ok {
        return Ok(Called::Returned(value));
    }
    Ok(Called::Raised(match value {
        Value::String(text) => Raised::Text(text.to_string_lossy()),
        Value::Table(kind) => Raised::Other(kind.get::<String>("kind").unwrap_or_default()),
        other => Raised::Other(other.type_name().to_owned()),
    }))
}

pub(crate) fn check_syntax(source: &str) -> Result<(), SyntaxError> {
    let lua = Lua::new_with(StdLib::NONE, LuaOptions::new()).map_err(host_failure)?;
    match load(&lua, source) {
        Ok(_) => Ok(()),
        Err(mlua::Error::SyntaxError { message, .. }) => {
            let (line, text) = contract::split_position(&message);
            Err(SyntaxError {
                line: line.unwrap_or(1),
                message: text.to_owned(),
            })
        }
        Err(e) => Err(host_failure(e)),
    }
}

fn host_failure(error: mlua::Error) -> SyntaxError {
    SyntaxError {
        line: 1,
        message: format!("The script engine failed: {error}"),
    }
}

pub(crate) fn run(job: &ScriptJob<'_>) -> ScriptRun {
    let log = LogBuffer::default();
    let end = run_script(job, &log)
        .unwrap_or_else(|e| contract::plain_error(&format!("The script engine failed: {e}")));
    ScriptRun {
        end,
        log: log.take(),
        requests: Vec::new(),
    }
}

fn run_script(job: &ScriptJob<'_>, log: &LogBuffer) -> mlua::Result<ScriptEnd> {
    let lua = new_lua()?;
    log::install(&lua, log)?;
    restrict(&lua)?;

    let chunk = match load(&lua, job.source) {
        Ok(chunk) => chunk,
        Err(mlua::Error::SyntaxError { message, .. }) => {
            return Ok(contract::script_error(&Raised::Text(message)));
        }
        Err(e) => return Err(e),
    };
    if let Called::Raised(raised) = protected(&lua, chunk, MultiValue::new())? {
        return Ok(contract::script_error(&raised));
    }
    let Value::Function(fetch) = lua.globals().get::<Value>("fetch")? else {
        return Ok(contract::plain_error("This script has no fetch function."));
    };

    let commodity: Table = contract::commodity_table(&lua, job)?;
    let request: Table = contract::request_table(&lua, job)?;
    let args = MultiValue::from_iter([Value::Table(commodity), Value::Table(request)]);
    Ok(match protected(&lua, fetch, args)? {
        Called::Returned(value) => ScriptEnd::Returned(contract::read_result(&value)),
        Called::Raised(raised) => contract::script_error(&raised),
    })
}
