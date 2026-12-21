//! One run: a fresh Luau VM, the sandbox and the globals allowlist (DOM-PRICE-PROVIDER 4.1,
//! 4.2), with the `http` table and the run limits (5.1, 4.3).

use std::cell::RefCell;

use kuducash_app::price_run::ports::{ScriptEnd, ScriptJob, ScriptRun, SyntaxError};
use mlua::{Function, Lua, LuaOptions, MultiValue, StdLib, Table, Value, chunk::ChunkMode};

use crate::contract::{self, CHUNK_NAME, Raised};
use crate::http::{self, HttpHost};
use crate::log::{self, LogBuffer};
use crate::{decimal, errors, json, limits};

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
const HOST_GLOBALS: &[&str] = &["log", "json", "decimal", "http"];

/// The Lua side of error handling, run before the script, given `convert` (see `errors`).
///
/// A host function's error reaches Lua as an opaque value that prints as a traceback. A
/// script should see a message, as it does for its own errors, so `pcall` and `xpcall`
/// are replaced by versions that convert it. `protect(f)` runs `f` in protected mode for
/// the host: a string error comes back as is, any other value as a table naming its type.
/// `xpcall` settles too: Luau doesn't call the handler for a memory error, and `convert`
/// has to see that error to record the limit.
const PRELUDE: &str = r#"
local convert, pcall_, xpcall_ = ...
local function settle(ok, ...)
  if ok then return ok, ... end
  return ok, (convert((...)))
end
local function pcall(f, ...) return settle(pcall_(f, ...)) end
local function xpcall(f, handler, ...)
  return settle(xpcall_(f, function(e) return handler(convert(e)) end, ...))
end
local function protect(f)
  local function handler(e)
    e = convert(e)
    if type(e) == "string" then return e end
    return { kind = typeof(e) }
  end
  return function(...) return xpcall_(f, handler, ...) end
end
return pcall, xpcall, protect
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

/// Replaces `pcall` and `xpcall`, and returns `protect`. Must run before the script does.
fn install_errors(lua: &Lua) -> mlua::Result<Function> {
    let convert = lua.create_function(errors::convert)?;
    let globals = lua.globals();
    let prelude = lua.load(PRELUDE).set_name("=host").into_function()?;
    let (pcall, xpcall, protect): (Function, Function, Function) = prelude.call((
        convert,
        globals.get::<Function>("pcall")?,
        globals.get::<Function>("xpcall")?,
    ))?;
    globals.raw_set("pcall", pcall)?;
    globals.raw_set("xpcall", xpcall)?;
    Ok(protect)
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

fn protected(lua: &Lua, protect: &Function, f: Function, args: MultiValue) -> mlua::Result<Called> {
    let wrap: Function = protect.call(f)?;
    let (ok, value): (bool, Value) = wrap.call(args)?;
    if ok {
        return Ok(Called::Returned(value));
    }
    Ok(Called::Raised(match value {
        Value::String(text) => {
            limits::note_message(lua, &text.as_bytes());
            Raised::Text(text.to_string_lossy())
        }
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
    let host = HttpHost {
        hosts: job.allowed_hosts,
        http: job.http,
        cancel: job.cancel,
        clock: job.monotonic.as_ref(),
        records: RefCell::new(Vec::new()),
    };
    let end = run_script(job, &log, &host);
    ScriptRun {
        end,
        log: log.take(),
        requests: host.records.into_inner(),
    }
}

/// Runs the script. A recorded limit or cancellation is the outcome, whatever else
/// happened (DOM-PRICE-PROVIDER 4.3).
fn run_script(job: &ScriptJob<'_>, log: &LogBuffer, host: &HttpHost<'_>) -> ScriptEnd {
    let lua = match new_lua() {
        Ok(lua) => lua,
        Err(e) => return engine_failure(&e),
    };
    let result = execute(&lua, job, log, host);
    if let Err(e) = &result {
        limits::note_error(&lua, e);
    }
    match (limits::recorded(&lua), result) {
        (Some(hit), _) => hit.end(),
        (None, Ok(end)) => end,
        (None, Err(e)) => engine_failure(&e),
    }
}

fn engine_failure(error: &mlua::Error) -> ScriptEnd {
    contract::plain_error(&format!("The script engine failed: {error}"))
}

fn execute(
    lua: &Lua,
    job: &ScriptJob<'_>,
    log: &LogBuffer,
    host: &HttpHost<'_>,
) -> mlua::Result<ScriptEnd> {
    // The `http` functions borrow the job, so they live in a scope that ends with the run.
    lua.scope(|scope| {
        log::install(lua, log)?;
        decimal::install(lua)?;
        json::install(lua)?;
        http::install(lua, scope, host)?;
        // The wrappers go in before the sandbox freezes the globals, so `_G.pcall` is the
        // wrapper too.
        let protect = install_errors(lua)?;
        restrict(lua)?;
        limits::install(lua, job.monotonic.clone(), job.cancel.clone())?;
        call_fetch(lua, &protect, job)
    })
}

/// Runs the chunk, then its `fetch`.
fn call_fetch(lua: &Lua, protect: &Function, job: &ScriptJob<'_>) -> mlua::Result<ScriptEnd> {
    let chunk = match load(lua, job.source) {
        Ok(chunk) => chunk,
        Err(mlua::Error::SyntaxError { message, .. }) => {
            return Ok(contract::script_error(lua, &Raised::Text(message)));
        }
        Err(e) => return Err(e),
    };
    if let Called::Raised(raised) = protected(lua, protect, chunk, MultiValue::new())? {
        return Ok(contract::script_error(lua, &raised));
    }
    let Value::Function(fetch) = lua.globals().get::<Value>("fetch")? else {
        return Ok(contract::plain_error("This script has no fetch function."));
    };

    let commodity: Table = contract::commodity_table(lua, job)?;
    let request: Table = contract::request_table(lua, job)?;
    let args = MultiValue::from_iter([Value::Table(commodity), Value::Table(request)]);
    Ok(match protected(lua, protect, fetch, args)? {
        Called::Returned(value) => ScriptEnd::Returned(contract::read_result(&value)),
        Called::Raised(raised) => contract::script_error(lua, &raised),
    })
}
