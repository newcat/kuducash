//! Outbound HTTPS for price-provider scripts (DOM-PRICE-PROVIDER 4.3, 5.1, ADR 0013).
//!
//! `NetClient` implements the `PriceHttp` port of `kuducash-app`: HTTPS only, no redirects
//! (the script engine follows them itself), no proxy, no cookies, globally routable
//! addresses only, and at most 1 MiB of decompressed body. URLs, headers and bodies are
//! never logged, and failure reasons never contain them: they reach the user verbatim.

mod body;
mod guard;
mod resolver;

use std::error::Error;
use std::io::{self, Read};
use std::net::IpAddr;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use kuducash_app::price_run::ports::{
    HttpFailure, HttpMethod, HttpRequest, HttpResponse, PriceHttp, RunCancel,
};
use reqwest::blocking::{Client, Response};
use reqwest::redirect::Policy;
use reqwest::{Method, Url};
use url::Host;

pub use body::read_capped;
pub use guard::is_global_unicast;
pub use resolver::{GuardedResolver, Lookup, LookupError, PrivateAddressError};

/// The largest response body, after decompression (DOM-PRICE-PROVIDER 4.3).
const MAX_BODY: usize = 1024 * 1024;

/// How often a waiting request looks at the cancellation flag.
const CANCEL_POLL: Duration = Duration::from_millis(50);

/// The HTTPS adapter of the `PriceHttp` port.
#[derive(Clone)]
pub struct NetClient {
    /// `None` when the client couldn't be built (no usable certificate store); every
    /// request then fails with a TLS failure rather than the app failing to start.
    client: Option<Client>,
}

impl std::fmt::Debug for NetClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NetClient")
    }
}

impl NetClient {
    /// A client that sends `User-Agent: KuduCash/<user_agent_version>` unless the request
    /// sets its own.
    #[must_use]
    pub fn new(user_agent_version: &str) -> NetClient {
        NetClient::with_resolver(user_agent_version, GuardedResolver::system())
    }

    fn with_resolver(user_agent_version: &str, resolver: GuardedResolver) -> NetClient {
        let user_agent = format!("KuduCash/{user_agent_version}");
        // reqwest's blocking client starts its own runtime, which mustn't happen on a
        // thread of another runtime (the server's), so it is built on a thread of its own.
        let client = thread::spawn(move || build_client(user_agent, resolver).ok())
            .join()
            .ok()
            .flatten();
        NetClient { client }
    }
}

fn build_client(user_agent: String, resolver: GuardedResolver) -> reqwest::Result<Client> {
    Client::builder()
        .user_agent(user_agent)
        .redirect(Policy::none())
        .no_proxy()
        .https_only(true)
        .dns_resolver(Arc::new(resolver))
        .gzip(true)
        .brotli(true)
        .deflate(true)
        // The caller's timeout applies per request; none on the client as a whole.
        .timeout(None)
        .build()
}

impl PriceHttp for NetClient {
    /// Runs the request on a worker thread and waits for it, looking at `cancel` every
    /// 50 ms. On a cancel or at the timeout it returns at once; the abandoned request
    /// ends by its own timeout.
    fn send(
        &self,
        req: &HttpRequest,
        timeout: Duration,
        cancel: &RunCancel,
    ) -> Result<HttpResponse, HttpFailure> {
        if cancel.is_cancelled() {
            return Err(HttpFailure::Cancelled);
        }
        let url = target_url(req)?;
        let Some(client) = self.client.clone() else {
            return Err(HttpFailure::Tls(
                "no trusted certificates are available".to_owned(),
            ));
        };
        let deadline = Instant::now() + timeout;
        let method = match req.method {
            HttpMethod::Get => Method::GET,
            HttpMethod::Post => Method::POST,
        };
        let headers = req.headers.clone();
        let body = req.body.clone();
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("kuducash-net".to_owned())
            .spawn(move || {
                let mut request = client.request(method, url).timeout(timeout);
                for (name, value) in headers {
                    request = request.header(name, value);
                }
                if let Some(body) = body {
                    request = request.body(body);
                }
                let result = request
                    .send()
                    .map_err(|err| failure_of(&err))
                    .and_then(|response| read_response(response, deadline));
                // The caller may have stopped waiting.
                let _ = tx.send(result);
            })
            .map_err(|_| HttpFailure::Connect("the request couldn't be started".to_owned()))?;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(HttpFailure::TimedOut);
            }
            match rx.recv_timeout(left.min(CANCEL_POLL)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if cancel.is_cancelled() {
                        return Err(HttpFailure::Cancelled);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(HttpFailure::Connect("the request failed".to_owned()));
                }
            }
        }
    }
}

/// The URL to send to: `req.url` with the host as `req.host` (no trailing dot), no
/// fragment and no user name or password (never sent as Basic auth). A host that ends up
/// an IP address is checked here, as it is never resolved: the host judged is the one
/// the URL holds after parsing, so `2130706433` or `127.1` count as `127.0.0.1`.
fn target_url(req: &HttpRequest) -> Result<Url, HttpFailure> {
    let invalid = || HttpFailure::Connect("the address is not valid".to_owned());
    let mut url = Url::parse(&req.url).map_err(|_| invalid())?;
    url.set_fragment(None);
    url.set_host(Some(&req.host)).map_err(|_| invalid())?;
    url.set_username("").map_err(|()| invalid())?;
    url.set_password(None).map_err(|()| invalid())?;
    let ip = match url.host() {
        Some(Host::Ipv4(v4)) => Some(IpAddr::V4(v4)),
        Some(Host::Ipv6(v6)) => Some(IpAddr::V6(v6)),
        Some(Host::Domain(_)) => None,
        None => return Err(invalid()),
    };
    if ip.is_some_and(|ip| !is_global_unicast(ip)) {
        return Err(HttpFailure::PrivateAddress);
    }
    Ok(url)
}

/// The status, the headers (names lowercase, as `http` keeps them) and the body, capped.
fn read_response(response: Response, deadline: Instant) -> Result<HttpResponse, HttpFailure> {
    let status = response.status().as_u16();
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_owned(),
                String::from_utf8_lossy(value.as_bytes()).into_owned(),
            )
        })
        .collect();
    let body = read_capped(
        Deadline {
            inner: response,
            deadline,
        },
        MAX_BODY,
    )?;
    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

/// A reader that stops at a deadline, so the body as a whole keeps to the request's
/// timeout (reqwest's blocking reads time out one read at a time).
struct Deadline<R> {
    inner: R,
    deadline: Instant,
}

impl<R: Read> Read for Deadline<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if Instant::now() >= self.deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.inner.read(buf)
    }
}

/// The failure of a request that got no response. The reasons are short and plain: they
/// reach the user verbatim, so they never hold the URL, a header or the body.
fn failure_of(err: &reqwest::Error) -> HttpFailure {
    if find::<PrivateAddressError>(err).is_some() {
        return HttpFailure::PrivateAddress;
    }
    if err.is_timeout()
        || find::<io::Error>(err).is_some_and(|io| io.kind() == io::ErrorKind::TimedOut)
    {
        return HttpFailure::TimedOut;
    }
    if let Some(tls) = find::<rustls::Error>(err) {
        return HttpFailure::Tls(tls_reason(tls).to_owned());
    }
    let reason = if err.is_builder() {
        "the request is not valid"
    } else if find::<LookupError>(err).is_some() {
        "the host name couldn't be found"
    } else if let Some(io) = find::<io::Error>(err) {
        match io.kind() {
            io::ErrorKind::ConnectionRefused => "the connection was refused",
            io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted => {
                "the connection was closed"
            }
            io::ErrorKind::HostUnreachable | io::ErrorKind::NetworkUnreachable => {
                "the host can't be reached"
            }
            _ if err.is_connect() => "the connection failed",
            _ => "the response couldn't be read",
        }
    } else if err.is_connect() {
        "the connection failed"
    } else {
        "the response couldn't be read"
    };
    HttpFailure::Connect(reason.to_owned())
}

fn tls_reason(err: &rustls::Error) -> &'static str {
    match err {
        rustls::Error::InvalidCertificate(_) => "the server's certificate isn't valid",
        _ => "the secure connection couldn't be set up",
    }
}

/// The first error of type `T` in `err`'s chain. An `io::Error` hides the error it wraps
/// from `source()`, so that one is looked at too.
fn find<'a, T: Error + 'static>(err: &'a (dyn Error + 'static)) -> Option<&'a T> {
    let mut next = Some(err);
    while let Some(err) = next {
        if let Some(found) = err.downcast_ref::<T>() {
            return Some(found);
        }
        if let Some(inner) = err.downcast_ref::<io::Error>().and_then(io::Error::get_ref)
            && let Some(found) = find::<T>(inner)
        {
            return Some(found);
        }
        next = err.source();
    }
    None
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::net::IpAddr;
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};

    use kuducash_app::price_run::ports::HttpMethod;

    use super::*;

    fn get(url: &str, host: &str) -> HttpRequest {
        HttpRequest {
            method: HttpMethod::Get,
            url: url.to_owned(),
            host: host.to_owned(),
            headers: vec![("authorization".to_owned(), "Bearer secret".to_owned())],
            body: None,
        }
    }

    fn client_with(
        lookup: impl Fn(&str) -> io::Result<Vec<IpAddr>> + Send + Sync + 'static,
    ) -> NetClient {
        NetClient::with_resolver("1.0", GuardedResolver::new(Box::new(lookup)))
    }

    const LONG: Duration = Duration::from_secs(10);

    #[test]
    fn dom_price_provider_ac10_send_refuses_a_private_resolution() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&asked);
        let client = client_with(move |host| {
            seen.lock().unwrap().push(host.to_owned());
            Ok(vec!["10.0.0.5".parse().unwrap()])
        });
        // The fragment and the trailing dot don't reach the resolver.
        let request = get("https://api.example.com./q?x=1#frag", "api.example.com");
        assert_eq!(
            client.send(&request, LONG, &RunCancel::new()),
            Err(HttpFailure::PrivateAddress)
        );
        assert_eq!(*asked.lock().unwrap(), vec!["api.example.com".to_owned()]);
    }

    #[test]
    fn dom_price_provider_ac10_send_refuses_private_ip_literals() {
        let client = client_with(|_| panic!("an IP literal is not looked up"));
        for (url, host) in [
            ("https://127.0.0.1/", "127.0.0.1"),
            ("https://[::1]/", "[::1]"),
            ("https://[::ffff:c0a8:10a]:8443/", "[::ffff:c0a8:10a]"),
            ("https://169.254.169.254/latest", "169.254.169.254"),
            // Hosts that only parsing turns into an IP address.
            ("https://api.example.com/", "2130706433"),
            ("https://api.example.com/", "127.1"),
            ("https://api.example.com/", "0x7f.0.0.1"),
        ] {
            assert_eq!(
                client.send(&get(url, host), LONG, &RunCancel::new()),
                Err(HttpFailure::PrivateAddress),
                "{url}"
            );
        }
    }

    #[test]
    fn the_target_url_has_no_credentials_fragment_or_trailing_dot() {
        let request = get(
            "https://user:pw@api.example.com.:8443/p?q=1#frag",
            "api.example.com",
        );
        let url = target_url(&request).unwrap();
        assert_eq!(url.as_str(), "https://api.example.com:8443/p?q=1");
        assert_eq!(url.username(), "");
        assert_eq!(url.password(), None);
    }

    #[test]
    fn a_public_ip_literal_is_sent_as_is() {
        let request = get("https://93.184.216.34/p", "93.184.216.34");
        assert_eq!(
            target_url(&request).unwrap().as_str(),
            "https://93.184.216.34/p"
        );
    }

    #[test]
    fn a_name_that_does_not_resolve_is_a_plain_connect_failure() {
        let client =
            client_with(|_| Err(io::Error::new(io::ErrorKind::NotFound, "api.example.com")));
        let request = get("https://api.example.com/secret?key=abc", "api.example.com");
        let Err(HttpFailure::Connect(reason)) = client.send(&request, LONG, &RunCancel::new())
        else {
            panic!("expected a connect failure");
        };
        assert_eq!(reason, "the host name couldn't be found");
    }

    /// A lookup that blocks until released, and says when it was entered.
    fn blocking_client() -> (NetClient, mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let entered_tx = Mutex::new(entered_tx);
        let release_rx = Mutex::new(release_rx);
        let client = client_with(move |_| {
            let _ = entered_tx.lock().unwrap().send(());
            let _ = release_rx.lock().unwrap().recv();
            Ok(vec!["10.0.0.5".parse().unwrap()])
        });
        (client, entered_rx, release_tx)
    }

    #[test]
    fn cancelling_ends_a_pending_request_at_once() {
        let (client, entered, release) = blocking_client();
        let cancel = RunCancel::new();
        let canceller = cancel.clone();
        let waiter = std::thread::spawn(move || {
            entered.recv().unwrap();
            canceller.cancel();
        });
        let request = get("https://api.example.com/", "api.example.com");
        assert_eq!(
            client.send(&request, LONG, &cancel),
            Err(HttpFailure::Cancelled)
        );
        waiter.join().unwrap();
        drop(release);
    }

    #[test]
    fn a_cancelled_run_sends_nothing() {
        let client = client_with(|_| panic!("nothing is looked up after a cancel"));
        let cancel = RunCancel::new();
        cancel.cancel();
        let request = get("https://api.example.com/", "api.example.com");
        assert_eq!(
            client.send(&request, LONG, &cancel),
            Err(HttpFailure::Cancelled)
        );
    }

    #[test]
    fn a_request_without_an_answer_times_out() {
        let (client, _entered, release) = blocking_client();
        let request = get("https://api.example.com/", "api.example.com");
        assert_eq!(
            client.send(&request, Duration::from_millis(100), &RunCancel::new()),
            Err(HttpFailure::TimedOut)
        );
        drop(release);
    }
}
