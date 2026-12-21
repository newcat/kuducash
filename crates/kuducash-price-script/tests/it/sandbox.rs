use kuducash_app::price_run::ports::{PriceScripts, ScriptEnd};
use kuducash_domain::price_provider::RawPrice;
use kuducash_price_script::LuauScripts;

use crate::{eval_text, returned, run, script_error};

#[test]
fn dom_price_provider_ac7_forbidden_globals() {
    for name in [
        "require",
        "io",
        "os",
        "coroutine",
        "loadstring",
        "debug",
        "getfenv",
        "setfenv",
        "collectgarbage",
        "print",
    ] {
        for body in [format!("{name}(1)"), format!("local x = {name}.x")] {
            let source = format!("function fetch() {body} end");
            let end = run(&source).end;
            assert!(
                matches!(end, ScriptEnd::ScriptError { .. }),
                "{body}: {end:?}"
            );
        }
    }
}

#[test]
fn dom_price_provider_ac7_exact_globals() {
    let names = eval_text(
        "(function() local k = {} for n in pairs(_G) do k[#k + 1] = n end \
         table.sort(k) return table.concat(k, ' ') end)()",
    );
    // 4.2's list, plus `_G` (how a script lists its globals).
    let mut expected = vec![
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
        "string",
        "table",
        "math",
        "utf8",
        "bit32",
        "buffer",
        "log",
        "json",
        "decimal",
        "http",
        "_G",
    ];
    expected.sort_unstable();
    assert_eq!(names, expected.join(" "));
}

#[test]
fn dom_price_provider_ac7_no_state_between_calls() {
    let source = "function fetch()
        local seen = x
        x = 1
        return { price = \"1\", currency = tostring(seen) }
    end";
    assert_eq!(returned(source).currency.as_deref(), Some("nil"));
    assert_eq!(returned(source).currency.as_deref(), Some("nil"));
}

#[test]
fn dom_price_provider_ac7_libraries_read_only() {
    let (message, line) = script_error("function fetch()\n  string.format = nil\nend");
    assert!(message.contains("readonly"), "{message}");
    assert_eq!(line, Some(2));
}

#[test]
fn bytecode_is_not_loaded() {
    let end = run("\u{1}garbage").end;
    assert!(matches!(end, ScriptEnd::ScriptError { .. }), "{end:?}");
}

#[test]
fn missing_fetch() {
    assert_eq!(
        script_error("local a = 1"),
        ("This script has no fetch function.".to_owned(), None)
    );
}

#[test]
fn script_error_line() {
    let source = "-- 1\n\n\n\n\nfunction fetch()\n  error(\"The bank answered 401\")\nend";
    assert_eq!(
        script_error(source),
        ("The bank answered 401".to_owned(), Some(7))
    );
    assert_eq!(
        script_error("function fetch() error(\"x\", 0) end"),
        ("x".to_owned(), None)
    );
}

#[test]
fn error_value_types_and_truncation() {
    assert_eq!(
        script_error("function fetch() error({}) end").0,
        "(an error value of type table)"
    );
    assert_eq!(
        script_error("function fetch() error(nil) end").0,
        "(an error value of type nil)"
    );
    let (message, _) = script_error("function fetch() error(string.rep(\"ä\", 600), 0) end");
    assert_eq!(message.chars().count(), 500);
    assert_eq!(message, "ä".repeat(500));
}

#[test]
fn top_level_errors_are_script_errors() {
    assert_eq!(
        script_error("\nerror(\"at load\")\nfunction fetch() end"),
        ("at load".to_owned(), Some(2))
    );
}

#[test]
fn log_joined_by_tabs_and_capped() {
    let run_ = run("function fetch()\n  log(\"a\", 1, true)\n  return { price = \"1\" }\nend");
    assert!(matches!(run_.end, ScriptEnd::Returned(_)), "{:?}", run_.end);
    assert_eq!(run_.log, "a\t1\ttrue\n");

    let big = run(
        "function fetch()\n  for i = 1, 70 do log(string.rep(\"x\", 1023)) end\n  return {}\nend",
    );
    assert!(matches!(big.end, ScriptEnd::Returned(_)), "{:?}", big.end);
    assert_eq!(big.log.len(), 64 * 1024);
}

#[test]
fn log_stops_formatting_once_full() {
    // Final review I1: 2000 references to an 8 MiB string would be 16 GB if each were
    // formatted before the cut.
    let run_ = run(
        "function fetch()\n  local s = string.rep('x', 8 * 1024 * 1024)\n  local t = {}\n  \
         for i = 1, 2000 do t[i] = s end\n  log(unpack(t))\n  log('more')\n  return {}\nend",
    );
    assert!(matches!(run_.end, ScriptEnd::Returned(_)), "{:?}", run_.end);
    assert_eq!(run_.log.len(), 64 * 1024);
    assert!(run_.log.bytes().all(|b| b == b'x'));
}

#[test]
fn commodity_and_request_tables() {
    let currency = eval_text(
        "commodity.namespace .. '|' .. commodity.symbol .. '|' .. commodity.name .. '|' \
         .. commodity.isin .. '|' .. commodity.params.fund_id .. '|' .. request.currency \
         .. '|' .. request.date",
    );
    assert_eq!(
        currency,
        "FUND|VWCE|Vanguard FTSE All-World|IE00BK5BQT80|12345|EUR|2026-12-21"
    );
    let (message, _) = script_error("function fetch(c) c.symbol = 'X' end");
    assert!(message.contains("readonly"), "{message}");
}

#[test]
fn result_is_read_into_raw_result() {
    let raw = returned("function fetch() return { price = '1.50', currency = 5, date = {} } end");
    assert_eq!(raw.price, RawPrice::Text("1.50".into()));
    assert_eq!(raw.currency, None);
    assert!(raw.currency_wrong_type && raw.date_wrong_type);
    assert_eq!(
        returned("function fetch() return { price = 2 } end").price,
        RawPrice::Number
    );
    assert_eq!(
        returned("function fetch() return {} end").price,
        RawPrice::Missing
    );
    assert_eq!(
        returned("function fetch() return { price = true } end").price,
        RawPrice::Other("boolean")
    );
}

#[test]
fn syntax_error_reports_line() {
    let error = LuauScripts::new()
        .check_syntax("function fetch()\n  local x = 1\n")
        .unwrap_err();
    assert_eq!(error.line, 3);
    assert!(
        error.message.to_lowercase().contains("end"),
        "{}",
        error.message
    );
    assert!(
        LuauScripts::new()
            .check_syntax("function fetch() end")
            .is_ok()
    );

    let (message, line) = script_error("function fetch()\n  local x = = 1\nend");
    assert_eq!(line, Some(2));
    assert!(!message.starts_with("provider:"), "{message}");
}

#[test]
fn pcall_wrappers_are_also_the_frozen_globals() {
    let outcome = eval_text(
        "(function() return tostring(rawequal(pcall, _G.pcall)) .. tostring(rawequal(xpcall, _G.xpcall)) \
         .. type(select(2, _G.pcall(json.decode, '{'))) end)()",
    );
    assert_eq!(outcome, "truetruestring");
}
