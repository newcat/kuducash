//! Who is asking: the client's address and whether the request arrived over HTTPS
//! (NFR-SECURITY 5.3).

use std::net::{IpAddr, SocketAddr};

use axum::http::HeaderMap;

use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Client {
    pub addr: IpAddr,
    pub https: bool,
}

impl Client {
    /// The socket's peer and the server's own scheme (plain HTTP: TLS comes from a
    /// reverse proxy).
    #[must_use]
    pub fn resolve(_config: &Config, peer: SocketAddr, _headers: &HeaderMap) -> Client {
        Client {
            addr: peer.ip(),
            https: false,
        }
    }
}
