//! Who is asking: the client's address and whether the request arrived over HTTPS
//! (NFR-SECURITY 5.3, 5.4).

use std::net::{IpAddr, SocketAddr};

use axum::http::HeaderMap;

use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Client {
    pub addr: IpAddr,
    pub https: bool,
    /// The request came through a trusted proxy.
    pub proxied: bool,
}

/// The address an IPv4-mapped IPv6 address stands for.
fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        IpAddr::V4(_) => ip,
    }
}

impl Client {
    /// From a trusted proxy: the right-most `X-Forwarded-For` entry that isn't a trusted
    /// proxy, and HTTPS if `X-Forwarded-Proto` says so. From anyone else: the socket's
    /// peer over plain HTTP (the server has no TLS of its own).
    #[must_use]
    pub fn resolve(config: &Config, peer: SocketAddr, headers: &HeaderMap) -> Client {
        let peer_ip = canonical(peer.ip());
        let trusted = |ip: &IpAddr| config.trusted_proxies.iter().any(|t| canonical(*t) == *ip);
        if !trusted(&peer_ip) {
            return Client {
                addr: peer_ip,
                https: false,
                proxied: false,
            };
        }
        let forwarded: Vec<&str> = headers
            .get_all("x-forwarded-for")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .map(str::trim)
            .collect();
        let mut addr = peer_ip;
        for entry in forwarded.iter().rev() {
            // An entry that isn't an address ends the search: what's left of it can't be
            // trusted.
            let Ok(ip) = entry.parse::<IpAddr>().map(canonical) else {
                break;
            };
            addr = ip;
            if !trusted(&ip) {
                break;
            }
        }
        let https = headers
            .get_all("x-forwarded-proto")
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .next_back()
            .is_some_and(|p| p.trim().eq_ignore_ascii_case("https"));
        Client {
            addr,
            https,
            proxied: true,
        }
    }

    /// Whether this client may send a passphrase or key (NFR-SECURITY 5.4). Only a direct
    /// loopback connection is local: through a proxy, the plain-HTTP leg may cross the
    /// network whatever address the proxy reports.
    #[must_use]
    pub fn unlock_allowed(&self, config: &Config) -> bool {
        self.https || (self.addr.is_loopback() && !self.proxied) || config.allow_insecure_http
    }
}
