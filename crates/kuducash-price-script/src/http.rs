//! `http.get` and `http.post` (DOM-PRICE-PROVIDER 5.1): the URL checks, the headers a
//! script may set, query strings, and the redirect rules. Each hop is checked before it
//! is sent; the network adapter never follows redirects itself.

use std::cell::RefCell;

use kuducash_app::price_run::ports::{
    HttpFailure, HttpMethod, HttpRequest, HttpResponse, Limit, Monotonic, PriceHttp, RequestRecord,
    RunCancel,
};
use kuducash_domain::price_provider::AllowedHosts;
use mlua::{Error, Lua, Result, Scope, Table, Value};
use url::Url;

use crate::limits::{self, Hit};

/// The most redirects followed for one call.
const MAX_REDIRECTS: usize = 5;
const USER_AGENT: &str = concat!("KuduCash/", env!("CARGO_PKG_VERSION"));
/// Headers KuduCash sets itself; any `Proxy-*` header too.
const FORBIDDEN_HEADERS: &[&str] = &[
    "host",
    "connection",
    "content-length",
    "transfer-encoding",
    "te",
    "upgrade",
    "trailer",
    "keep-alive",
    "expect",
];
/// The most headers a script may set on one request.
const MAX_HEADERS: usize = 64;
/// The most bytes of header names and values a script may set on one request.
const MAX_HEADER_BYTES: usize = 64 * 1024;
/// The most bytes of query names and values a script may add to one request.
const MAX_QUERY_BYTES: usize = 64 * 1024;
/// The headers kept on a redirect to another host.
const CROSS_HOST_HEADERS: &[&str] = &["user-agent", "accept"];

/// What a run's `http` functions use, and the requests they made.
pub(crate) struct HttpHost<'a> {
    pub(crate) hosts: &'a AllowedHosts,
    pub(crate) http: &'a dyn PriceHttp,
    pub(crate) cancel: &'a RunCancel,
    pub(crate) clock: &'a dyn Monotonic,
    pub(crate) records: RefCell<Vec<RequestRecord>>,
}

/// The network failures raised so far, as (message, host). An uncaught error whose message
/// is one of these ends the run with `NetworkError` rather than `ScriptError` (3.5).
#[derive(Default)]
pub(crate) struct NetworkFailures(Vec<(String, String)>);

impl NetworkFailures {
    /// The host of the network failure raised with `message`.
    pub(crate) fn host_of(&self, message: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(m, _)| m == message)
            .map(|(_, host)| host.as_str())
    }
}

/// Installs the `http` table, with functions that live as long as `scope`.
pub(crate) fn install<'s>(
    lua: &Lua,
    scope: &'s Scope<'s, '_>,
    host: &'s HttpHost<'_>,
) -> Result<()> {
    lua.set_app_data(NetworkFailures::default());
    let get =
        scope.create_function(move |lua, (url, opts): (mlua::LuaString, Option<Table>)| {
            host.call(lua, HttpMethod::Get, &url.to_str()?, opts.as_ref())
        })?;
    let post =
        scope.create_function(move |lua, (url, opts): (mlua::LuaString, Option<Table>)| {
            host.call(lua, HttpMethod::Post, &url.to_str()?, opts.as_ref())
        })?;
    let table = lua.create_table()?;
    table.set("get", get)?;
    table.set("post", post)?;
    table.set_readonly(true);
    lua.globals().set("http", table)
}

fn refuse<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::runtime(message.into()))
}

/// Checks a URL's scheme and host, and returns the host as compared: IDNA-normalised and
/// without a trailing dot.
fn check_url(hosts: &AllowedHosts, url: &Url) -> Result<String> {
    if url.scheme() != "https" {
        return refuse("Providers can only use https.");
    }
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_suffix('.').unwrap_or(host);
    if !hosts.contains(host) {
        return refuse(format!("{host} is not in this provider's allowed hosts."));
    }
    Ok(host.to_owned())
}

/// A header name as HTTP allows it (a token).
fn is_token(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

/// The name–value pairs of a script's table, as text, refused once there are more than
/// `max_pairs` or their text passes `max_bytes`. Each pair is measured before it is
/// copied, so a large table or value costs no more than the limit.
fn read_pairs(
    table: &Table,
    max_pairs: usize,
    max_bytes: usize,
    too_many: &str,
    too_large: &str,
) -> Result<Vec<(String, String)>> {
    let mut pairs = Vec::new();
    let mut bytes = 0usize;
    for pair in table.pairs::<mlua::LuaString, mlua::LuaString>() {
        let (name, value) = pair?;
        if pairs.len() == max_pairs {
            return refuse(too_many);
        }
        bytes += name.as_bytes().len() + value.as_bytes().len();
        if bytes > max_bytes {
            return refuse(too_large);
        }
        pairs.push((name.to_str()?.to_owned(), value.to_str()?.to_owned()));
    }
    Ok(pairs)
}

/// The script's headers, lowercase and sorted, with the default `User-Agent` added. A
/// name set twice in different cases is refused: a Lua table has no order, so neither
/// spelling could win reliably.
fn read_headers(table: Option<Table>) -> Result<Vec<(String, String)>> {
    let mut headers: Vec<(String, String)> = Vec::new();
    if let Some(table) = table {
        let pairs = read_pairs(
            &table,
            MAX_HEADERS,
            MAX_HEADER_BYTES,
            "A request can have at most 64 headers.",
            "A request's headers can be at most 64 KiB.",
        )?;
        for (name, value) in pairs {
            let lower = name.to_ascii_lowercase();
            if FORBIDDEN_HEADERS.contains(&lower.as_str()) || lower.starts_with("proxy-") {
                return refuse(format!("KuduCash sets the {name} header itself."));
            }
            if !is_token(&name) || value.bytes().any(|b| matches!(b, b'\r' | b'\n' | 0)) {
                return refuse(format!("{name} is not a valid header."));
            }
            if headers.iter().any(|(seen, _)| *seen == lower) {
                return refuse(format!("The {lower} header is set twice."));
            }
            headers.push((lower, value));
        }
    }
    if !headers.iter().any(|(name, _)| name == "user-agent") {
        headers.push(("user-agent".to_owned(), USER_AGENT.to_owned()));
    }
    headers.sort();
    Ok(headers)
}

/// Percent-encodes everything but the unreserved characters of RFC 3986 (a space is
/// `%20`, not `+`).
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Appends `query`, sorted by name, to the URL's own query.
fn append_query(url: &mut Url, query: Option<Table>) -> Result<()> {
    let Some(query) = query else {
        return Ok(());
    };
    // Names are unique, so all pairs but one count at least a byte: the byte limit bounds
    // the count too.
    let mut pairs: Vec<String> = read_pairs(
        &query,
        MAX_QUERY_BYTES,
        MAX_QUERY_BYTES,
        "A request's query can be at most 64 KiB.",
        "A request's query can be at most 64 KiB.",
    )?
    .into_iter()
    .map(|(name, value)| format!("{}={}", encode(&name), encode(&value)))
    .collect();
    if pairs.is_empty() {
        return Ok(());
    }
    pairs.sort();
    let added = pairs.join("&");
    let full = match url.query() {
        Some(own) if !own.is_empty() => format!("{own}&{added}"),
        _ => added,
    };
    url.set_query(Some(&full));
    Ok(())
}

/// Where a redirect response points, if it is one.
fn redirect_target(response: &HttpResponse, from: &Url) -> Option<Url> {
    if !matches!(response.status, 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let location = response
        .headers
        .iter()
        .find(|(name, _)| name == "location")?;
    from.join(&location.1).ok()
}

impl HttpHost<'_> {
    fn call(
        &self,
        lua: &Lua,
        method: HttpMethod,
        url: &str,
        opts: Option<&Table>,
    ) -> Result<Table> {
        limits::check(lua)?;
        let Ok(mut url) = Url::parse(url) else {
            return refuse("This is not a valid URL.");
        };
        let field = |name: &str| -> Result<Option<Table>> {
            opts.map_or(Ok(None), |opts| opts.get::<Option<Table>>(name))
        };
        let headers = read_headers(field("headers")?)?;
        append_query(&mut url, field("query")?)?;
        let body = match (method, opts) {
            (HttpMethod::Post, Some(opts)) => opts
                .get::<Option<mlua::LuaString>>("body")?
                .map(|body| body.as_bytes().to_vec()),
            _ => None,
        };
        let host = check_url(self.hosts, &url)?;
        let mut request = HttpRequest {
            method,
            url: url.to_string(),
            host,
            headers,
            body,
        };
        let mut redirects = 0;
        loop {
            let response = self.send(lua, &request, &url)?;
            let next = match redirect_target(&response, &url) {
                Some(next) if redirects < MAX_REDIRECTS => next,
                _ => return response_table(lua, response),
            };
            redirects += 1;
            let next_host = check_url(self.hosts, &next)?;
            let to_get = response.status == 303
                || (matches!(response.status, 301 | 302) && request.method == HttpMethod::Post);
            if to_get {
                request.method = HttpMethod::Get;
                request.body = None;
            }
            if next_host != request.host {
                request
                    .headers
                    .retain(|(name, _)| CROSS_HOST_HEADERS.contains(&name.as_str()));
            }
            request.url = next.to_string();
            request.host = next_host;
            url = next;
        }
    }

    /// Sends one request and records it. It counts towards the request limit, and its
    /// timeout is the lesser of 10 s and the wall time left. A transport failure raises a
    /// network error; a body too large, a cancellation or the end of the wall time ends
    /// the run.
    fn send(&self, lua: &Lua, request: &HttpRequest, url: &Url) -> Result<HttpResponse> {
        limits::count_request(lua)?;
        let started = self.clock.now();
        let timeout = limits::request_timeout(lua, started)?;
        let result = self.http.send(request, timeout, self.cancel);
        let ended = self.clock.now();
        self.records.borrow_mut().push(RequestRecord {
            method: request.method,
            host: request.host.clone(),
            path: url.path().to_owned(),
            status: result.as_ref().ok().map(|r| r.status),
            elapsed: ended.saturating_sub(started),
        });
        let failure = match result {
            Ok(response) => {
                limits::check_wall(lua, ended)?;
                return Ok(response);
            }
            Err(failure) => failure,
        };
        let host = &request.host;
        // The message is also the `NetworkError` reason.
        let message = match failure {
            HttpFailure::TooLarge => {
                return Err(limits::record(lua, Hit::Exceeded(Limit::ResponseSize)));
            }
            HttpFailure::Cancelled => return Err(limits::record(lua, Hit::Cancelled)),
            HttpFailure::TimedOut => {
                // A request cut short by the wall time is the run timing out.
                limits::check_wall(lua, ended)?;
                format!("{host} didn't answer in time.")
            }
            HttpFailure::PrivateAddress => {
                format!("{host} is on a private network, which providers can't reach.")
            }
            HttpFailure::Connect(reason) => format!("Couldn't connect to {host}: {reason}"),
            HttpFailure::Tls(reason) => {
                format!("The secure connection to {host} failed: {reason}")
            }
        };
        if let Some(mut failures) = lua.app_data_mut::<NetworkFailures>() {
            failures.0.push((message.clone(), host.clone()));
        }
        Err(Error::runtime(message))
    }
}

/// `{ status, headers, body }`, with lowercase header names; repeated headers are joined
/// with ", ".
fn response_table(lua: &Lua, response: HttpResponse) -> Result<Table> {
    let headers = lua.create_table()?;
    for (name, value) in response.headers {
        let joined = match headers.raw_get::<Option<String>>(name.as_str())? {
            Some(previous) => format!("{previous}, {value}"),
            None => value,
        };
        headers.raw_set(name, joined)?;
    }
    let table = lua.create_table()?;
    table.raw_set("status", Value::Integer(response.status.into()))?;
    table.raw_set("headers", headers)?;
    table.raw_set("body", lua.create_string(response.body)?)?;
    Ok(table)
}
