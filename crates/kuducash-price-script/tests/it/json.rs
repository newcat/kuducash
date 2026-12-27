use crate::{caught, eval, returned};
use kuducash_domain::price_provider::RawPrice;

#[track_caller]
fn is(expr: &str, expected: &str) {
    assert_eq!(eval(expr).as_deref(), Ok(expected), "{expr}");
}

#[test]
fn dom_price_provider_ac11_decode_numbers_as_exact_decimals() {
    is(
        "json.decode('{\"p\": 123.4500, \"q\": 1.5e3}').p",
        "123.4500",
    );
    is("json.decode('{\"p\": 123.4500, \"q\": 1.5e3}').q", "1500");
    is("json.decode('[2.50e-1]')[1]", "0.250");
    is("json.decode('-0.5')", "-0.5");
}

#[test]
fn dom_price_provider_ac11_numbers_beyond_a_decimal_decode_to_their_text() {
    for number in [
        "1e30",
        "1e-30",
        "12345678901234567890123456789",
        "-2.9292474087426768814781433100",
        "1E+999999999999",
    ] {
        is(&format!("json.decode('{number}')"), number);
        is(&format!("type(json.decode('{number}'))"), "string");
    }
}

#[test]
fn dom_price_provider_ac11_a_number_beyond_a_decimal_leaves_the_others_exact() {
    let raw = returned(
        "function fetch()
           local q = json.decode('{\"price\":456.8,\"changePercent\":2.9292474087426768814781433100}')
           return { price = q.price, currency = q.changePercent }
         end",
    );
    assert_eq!(raw.price, RawPrice::Decimal("456.8".parse().unwrap()));
    assert_eq!(
        raw.currency.as_deref(),
        Some("2.9292474087426768814781433100")
    );
}

#[test]
fn a_number_decoded_to_text_is_never_calculated_with_as_a_decimal() {
    assert_eq!(
        caught("json.decode('2.9292474087426768814781433100') * decimal('2')"),
        "Use decimal(...) instead of a number."
    );
    // `decimal(text)` refuses what it can't hold exactly; it doesn't round.
    assert_eq!(
        caught("decimal(json.decode('12345678901.1234567890123456789012'))"),
        "'12345678901.1234567890123456789012' is not a decimal."
    );
}

#[test]
fn decode_values() {
    is("json.decode('\"a\\\\u00e4\\\\n\"')", "aä\n");
    is("json.decode('true')", "true");
    is("json.decode('[1,[2]]')[2][1]", "2");
    is("json.decode('{\"a\":null}').a == json.null", "true");
    is("#json.decode('[1,2,3]')", "3");
    is("json.decode('[]') ~= nil", "true");
}

#[test]
fn decode_errors_have_a_position_and_do_not_quote_the_input() {
    let message = caught("json.decode('{\"hunter2\": oops}')");
    assert!(
        message.starts_with("Invalid JSON at line 1, column "),
        "{message}"
    );
    assert!(
        !message.contains("hunter2") && !message.contains("oops"),
        "{message}"
    );
}

#[test]
fn json_deep_nesting_is_an_error() {
    // Review Focus 2: neither an unclosed nor a balanced run of brackets may crash.
    is(
        "(function() local ok, e = pcall(json.decode, string.rep('[', 100000)) return tostring(ok) .. ':' .. #e > 0 end)()".replace("#e > 0", "(#e > 0 and 'msg' or '')").as_str(),
        "false:msg",
    );
    is(
        "(function() local ok, e = pcall(json.decode, string.rep('[', 100000) .. string.rep(']', 100000)) return tostring(ok) .. ':' .. e end)()",
        "false:provider:2: This JSON is nested too deeply.",
    );
}

#[test]
fn dom_price_provider_ac11_encode() {
    is(
        "json.encode({a = decimal('1.50'), b = 3, c = json.null})",
        "{\"a\":1.5,\"b\":3,\"c\":null}",
    );
    is("json.encode({1, 2, decimal('2.0')})", "[1,2,2]");
    is(
        "json.encode({[10] = 'a', [2] = 'b', x = true})",
        "{\"2\":\"b\",\"10\":\"a\",\"x\":true}",
    );
    is("json.encode({})", "{}");
    is("json.encode('a\"b')", "\"a\\\"b\"");
    is("json.encode(decimal('-0.0010'))", "-0.001");
    is("json.encode(2^53)", "9007199254740992");
    assert_eq!(
        caught("json.encode({x = 0.5})"),
        "Use decimal(...) for fractional numbers."
    );
    assert!(caught("json.encode(string.format)").contains("function"));
    assert!(caught("json.encode({[true] = 1})").contains("keys"));
}

#[test]
fn encode_stops_at_cycles() {
    let message = caught("(function() local t = {} t.t = t return json.encode(t) end)()");
    assert!(message.contains("too deeply"), "{message}");
}

#[test]
fn decode_then_encode_round_trips_prices() {
    is(
        "json.encode(json.decode('{\"p\":123.4500}'))",
        "{\"p\":123.45}",
    );
}

#[test]
fn a_decoded_price_is_a_decimal_result() {
    let raw = returned("function fetch() return { price = json.decode('{\"p\": 98.4120}').p } end");
    assert_eq!(raw.price, RawPrice::Decimal("98.4120".parse().unwrap()));
}

#[test]
fn an_uncaught_host_error_is_a_script_error_with_the_line_of_the_call() {
    let (message, line) =
        crate::script_error("function fetch()\n  local x = json.decode('{')\nend");
    assert!(
        message.starts_with("Invalid JSON at line 1, column "),
        "{message}"
    );
    assert!(!message.contains("traceback"), "{message}");
    assert_eq!(line, Some(2));
}

#[test]
fn the_spec_example_computes_the_price_per_share() {
    let raw = returned(
        "function fetch(commodity, request)
           local q = json.decode('{\"cents_per_10\": 98412, \"ccy\": \"EUR\"}')
           return { price = q.cents_per_10:div(1000, 4), currency = q.ccy, date = request.date }
         end",
    );
    assert_eq!(raw.price, RawPrice::Decimal("98.4120".parse().unwrap()));
    assert_eq!(raw.currency.as_deref(), Some("EUR"));
    assert_eq!(raw.date.as_deref(), Some("2026-12-21"));
}

#[test]
fn encode_budget_stops_shared_subtables() {
    // Final review I1: a tower of shared subtables is 2^40 nodes when walked; encoding
    // stops at the output budget with a catchable error instead of walking it all.
    assert_eq!(
        caught(
            "(function() local t = {} for i = 1, 40 do t = {t, t} end return json.encode(t) end)()"
        ),
        "This value is too large to encode as JSON."
    );
}

#[test]
fn encode_budget_counts_strings_before_copying_them() {
    // Final review I1: 2000 references to an 8 MiB string would be 16 GB if copied.
    assert_eq!(
        caught(
            "(function() local s = string.rep('x', 8 * 1024 * 1024) local t = {} \
             for i = 1, 2000 do t[i] = s end return json.encode(t) end)()"
        ),
        "This value is too large to encode as JSON."
    );
    assert_eq!(
        caught("json.encode(string.rep('x', 1024 * 1024))"),
        "This value is too large to encode as JSON."
    );
    // Escaping that grows the text past the budget is caught too.
    assert_eq!(
        caught("json.encode(string.rep('\\1', 200 * 1024))"),
        "This value is too large to encode as JSON."
    );
    is("#json.encode(string.rep('x', 1000000))", "1000002");
}
