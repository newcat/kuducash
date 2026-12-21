//! `http.get` and `http.post`: URL checks, headers, query strings and redirects
//! (DOM-PRICE-PROVIDER 5.1).

use kuducash_app::price_run::fake::{FakeHttp, FakeReply, SentRequest};
use kuducash_app::price_run::ports::{HttpFailure, HttpMethod, ScriptEnd, ScriptRun};

use crate::run_with;

const UA: &str = concat!("KuduCash/", env!("CARGO_PKG_VERSION"));

/// A script whose `fetch` runs `body` and returns its string value as the currency.
fn fetch_returning(body: &str) -> String {
    format!("function fetch()\n  {body}\nend")
}

/// The caught error of calling `call`, without the position.
fn caught_with(call: &str, hosts: &[&str], http: &FakeHttp) -> String {
    let source = fetch_returning(&format!(
        "local ok, e = pcall(function() return {call} end)\n  \
         return {{ price = '1', currency = ok and 'no error' or e }}"
    ));
    let message = returned_currency(&run_with(&source, hosts, http));
    match message.strip_prefix("provider:") {
        Some(rest) => rest
            .split_once(": ")
            .map_or(message.clone(), |(_, m)| m.to_owned()),
        None => message,
    }
}

fn returned_currency(run: &ScriptRun) -> String {
    match &run.end {
        ScriptEnd::Returned(raw) => raw.currency.clone().unwrap_or_default(),
        other => panic!("expected a result, got {other:?}"),
    }
}

fn header<'a>(sent: &'a SentRequest, name: &str) -> Option<&'a str> {
    sent.request
        .headers
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn redirect(status: u16, to: &str) -> FakeReply {
    FakeReply::with_headers(status, &[("Location", to)], "")
}

#[test]
fn dom_price_provider_ac9_refusals() {
    let hosts = ["api.example.com"];
    let http = FakeHttp::new().then(redirect(302, "https://other.example.com/"));
    assert_eq!(
        caught_with("http.get('http://api.example.com/')", &hosts, &http),
        "Providers can only use https."
    );
    assert_eq!(
        caught_with("http.get('https://other.example.com/')", &hosts, &http),
        "other.example.com is not in this provider's allowed hosts."
    );
    assert_eq!(
        caught_with("http.get('https://api.example.com/')", &hosts, &http),
        "other.example.com is not in this provider's allowed hosts."
    );
    let sent = http.sent();
    assert_eq!(sent.len(), 1, "only the request to api.example.com");
    assert!(sent.iter().all(|s| s.request.host == "api.example.com"));
}

#[test]
fn dom_price_provider_ac9_redirect_drops_headers_across_hosts() {
    let http = FakeHttp::new().then(redirect(302, "https://b.example.com/next"));
    let source = fetch_returning(
        "local r = http.post('https://a.example.com/start', { body = 'secret=1', \
         headers = { Authorization = 'Bearer x', ['X-Key'] = 'k' } })\n  \
         return { price = '1', currency = tostring(r.status) }",
    );
    let run = run_with(&source, &["a.example.com", "b.example.com"], &http);
    assert_eq!(returned_currency(&run), "404");
    let sent = http.sent();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].request.method, HttpMethod::Post);
    assert_eq!(sent[0].request.body.as_deref(), Some(&b"secret=1"[..]));
    assert_eq!(header(&sent[0], "authorization"), Some("Bearer x"));
    assert_eq!(header(&sent[0], "x-key"), Some("k"));

    let to_b = &sent[1];
    assert_eq!(to_b.request.method, HttpMethod::Get);
    assert_eq!(to_b.request.host, "b.example.com");
    assert_eq!(to_b.request.url, "https://b.example.com/next");
    assert_eq!(to_b.request.body, None);
    assert_eq!(header(to_b, "authorization"), None);
    assert_eq!(header(to_b, "x-key"), None);
    assert_eq!(header(to_b, "user-agent"), Some(UA));
}

#[test]
fn dom_price_provider_ac9_307_keeps_method_body_headers() {
    let http = FakeHttp::new()
        .then(redirect(307, "/again"))
        .then(FakeReply::status(200, "ok"));
    let source = fetch_returning(
        "local r = http.post('https://a.example.com/start', { body = 'b', \
         headers = { Authorization = 'Bearer x', ['X-Key'] = 'k' } })\n  \
         return { price = '1', currency = r.body }",
    );
    let run = run_with(&source, &["a.example.com", "b.example.com"], &http);
    assert_eq!(returned_currency(&run), "ok");
    let sent = http.sent();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[1].request.url, "https://a.example.com/again");
    assert_eq!(sent[1].request.method, HttpMethod::Post);
    assert_eq!(sent[1].request.body.as_deref(), Some(&b"b"[..]));
    assert_eq!(sent[1].request.headers, sent[0].request.headers);
}

#[test]
fn redirect_method_rules() {
    // 303 turns any method into GET; 301 and 302 turn POST into GET; 308 keeps it.
    for (status, method) in [
        (301, HttpMethod::Get),
        (302, HttpMethod::Get),
        (303, HttpMethod::Get),
        (308, HttpMethod::Post),
    ] {
        let http = FakeHttp::new().then(redirect(status, "/b"));
        let source = fetch_returning(
            "http.post('https://a.example.com/a', { body = 'x' })\n  return { price = '1' }",
        );
        run_with(&source, &["a.example.com"], &http);
        let sent = http.sent();
        assert_eq!(sent[1].request.method, method, "{status}");
        assert_eq!(
            sent[1].request.body.is_some(),
            method == HttpMethod::Post,
            "{status}"
        );
    }
}

#[test]
fn at_most_five_redirects_are_followed() {
    let http = FakeHttp::always(redirect(302, "/loop"));
    let source = fetch_returning(
        "local r = http.get('https://a.example.com/')\n  \
         return { price = '1', currency = tostring(r.status) }",
    );
    let run = run_with(&source, &["a.example.com"], &http);
    assert_eq!(returned_currency(&run), "302");
    assert_eq!(http.sent().len(), 6);
}

#[test]
fn dom_price_provider_ac9_forbidden_headers() {
    let http = FakeHttp::new();
    for name in ["Host", "Transfer-Encoding", "proxy-authorization", "TE"] {
        assert_eq!(
            caught_with(
                &format!(
                    "http.get('https://api.example.com/', {{ headers = {{ ['{name}'] = 'x' }} }})"
                ),
                &["api.example.com"],
                &http,
            ),
            format!("KuduCash sets the {name} header itself.")
        );
    }
    assert!(http.sent().is_empty());
}

#[test]
fn host_matching_normalised() {
    let http = FakeHttp::new();
    let get =
        |url: &str, hosts: &[&str]| caught_with(&format!("http.get('{url}').status"), hosts, &http);
    assert_eq!(
        get("https://API.Example.com./x", &["api.example.com"]),
        "no error"
    );
    assert_eq!(
        get("https://xn--bcher-kva.example/", &["bücher.example"]),
        "no error"
    );
    assert_eq!(
        get("https://bücher.example/", &["BÜCHER.example."]),
        "no error"
    );
    let hosts: Vec<String> = http.sent().iter().map(|s| s.request.host.clone()).collect();
    assert_eq!(
        hosts,
        [
            "api.example.com",
            "xn--bcher-kva.example",
            "xn--bcher-kva.example"
        ]
    );
}

#[test]
fn query_appended_and_encoded() {
    let http = FakeHttp::new();
    let source = fetch_returning(
        "http.get('https://api.example.com/q?x=1', { query = { q = 'a b', z = 'ä&=' } })\n  \
         http.get('https://api.example.com/q', { query = { q = 'a b' } })\n  \
         return { price = '1' }",
    );
    run_with(&source, &["api.example.com"], &http);
    let sent = http.sent();
    assert_eq!(
        sent[0].request.url,
        "https://api.example.com/q?x=1&q=a%20b&z=%C3%A4%26%3D"
    );
    assert_eq!(sent[1].request.url, "https://api.example.com/q?q=a%20b");
}

#[test]
fn user_agent_default() {
    let http = FakeHttp::new();
    let source = fetch_returning(
        "http.get('https://api.example.com/')\n  \
         http.get('https://api.example.com/', { headers = { ['User-Agent'] = 'mine' } })\n  \
         return { price = '1' }",
    );
    run_with(&source, &["api.example.com"], &http);
    let sent = http.sent();
    assert_eq!(header(&sent[0], "user-agent"), Some(UA));
    assert_eq!(header(&sent[1], "user-agent"), Some("mine"));
    assert_eq!(sent[1].request.headers.len(), 1);
}

#[test]
fn response_table_and_records() {
    let http = FakeHttp::new().then(FakeReply::with_headers(
        500,
        &[("Content-Type", "application/json")],
        "{}",
    ));
    let source = fetch_returning(
        "local r = http.get('https://api.example.com/path/x?secret=1')\n  \
         return { price = '1', currency = r.status .. '|' .. r.headers['content-type'] .. '|' .. r.body }",
    );
    let run = run_with(&source, &["api.example.com"], &http);
    assert_eq!(returned_currency(&run), "500|application/json|{}");
    assert_eq!(run.requests.len(), 1);
    let record = &run.requests[0];
    assert_eq!(record.method, HttpMethod::Get);
    assert_eq!(record.host, "api.example.com");
    assert_eq!(record.path, "/path/x");
    assert_eq!(record.status, Some(500));
}

#[test]
fn uncaught_network_failure() {
    let http = FakeHttp::always(FakeReply::Fail(HttpFailure::Connect("refused".into())));
    let source = fetch_returning("http.get('https://api.example.com/')");
    let run = run_with(&source, &["api.example.com"], &http);
    match run.end {
        ScriptEnd::NetworkError { host, reason } => {
            assert_eq!(host, "api.example.com");
            assert!(reason.contains("refused"), "{reason}");
        }
        other => panic!("expected a network error, got {other:?}"),
    }
    assert_eq!(run.requests.len(), 1);
    assert_eq!(run.requests[0].status, None);
}

#[test]
fn caught_network_failure_and_private_address() {
    let http = FakeHttp::always(FakeReply::Fail(HttpFailure::PrivateAddress));
    assert_eq!(
        caught_with(
            "http.get('https://api.example.com/')",
            &["api.example.com"],
            &http
        ),
        "api.example.com is on a private network, which providers can't reach."
    );
}

#[test]
fn uncaught_refusal_is_a_script_error() {
    let source = fetch_returning("\n  http.get('http://api.example.com/')");
    let run = run_with(&source, &["api.example.com"], &FakeHttp::new());
    assert_eq!(
        run.end,
        ScriptEnd::ScriptError {
            message: "Providers can only use https.".into(),
            line: Some(3),
        }
    );
}

#[test]
fn header_and_query_limits() {
    // Final review I1: headers and query values are bounded before they are copied.
    let http = FakeHttp::new();
    let get = |opts: &str| {
        caught_with(
            &format!(
                "(function() local big = string.rep('x', 8 * 1024 * 1024) local many = {{}} \
                 for i = 1, 65 do many['x-h' .. i] = 'v' end \
                 return http.get('https://api.example.com/', {opts}).status end)()"
            ),
            &["api.example.com"],
            &http,
        )
    };
    assert_eq!(
        get("{ headers = many }"),
        "A request can have at most 64 headers."
    );
    assert_eq!(
        get("{ headers = { ['X-Big'] = big } }"),
        "A request's headers can be at most 64 KiB."
    );
    assert_eq!(
        get("{ query = { q = big } }"),
        "A request's query can be at most 64 KiB."
    );
    assert!(http.sent().is_empty());
    assert_eq!(
        get(
            "{ headers = { ['X-A'] = string.rep('x', 60000) }, query = { q = string.rep('x', 60000) } }"
        ),
        "no error"
    );
}

#[test]
fn header_names_set_twice_are_refused() {
    // Final review M6: names are compared after lowercasing. Which of two spellings a
    // table lists last isn't defined in Lua, so neither wins: the call is refused.
    let http = FakeHttp::new();
    assert_eq!(
        caught_with(
            "http.get('https://api.example.com/', { headers = { Accept = 'a', accept = 'b' } })",
            &["api.example.com"],
            &http,
        ),
        "The accept header is set twice."
    );
    assert!(http.sent().is_empty());
}
