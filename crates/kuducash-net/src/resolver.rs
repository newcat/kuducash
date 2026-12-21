//! DNS resolution behind the address guard (DOM-PRICE-PROVIDER 5.1). reqwest connects only
//! to the addresses this resolver returns, so the address checked is the address connected
//! to, however the name resolves on another lookup.

use std::error::Error;
use std::fmt;
use std::io;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

use crate::guard::is_global_unicast;

/// A host-name lookup: the system resolver, or a fake in tests.
pub type Lookup = dyn Fn(&str) -> io::Result<Vec<IpAddr>> + Send + Sync;

/// The marker error of a name with no globally routable address. `send` maps it to
/// `HttpFailure::PrivateAddress`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivateAddressError;

impl fmt::Display for PrivateAddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the host has no public address")
    }
}

impl Error for PrivateAddressError {}

/// The marker error of a name the lookup couldn't resolve. The lookup's own error isn't
/// kept: it may name the host, and `send` gives a plain reason instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookupError;

impl fmt::Display for LookupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the host name couldn't be resolved")
    }
}

impl Error for LookupError {}

type BoxError = Box<dyn Error + Send + Sync>;

/// Resolves with `lookup` and drops every address that isn't globally routable unicast.
#[derive(Clone)]
pub struct GuardedResolver {
    lookup: Arc<Lookup>,
}

impl fmt::Debug for GuardedResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GuardedResolver")
    }
}

impl GuardedResolver {
    #[must_use]
    pub fn new(lookup: Box<Lookup>) -> GuardedResolver {
        GuardedResolver {
            lookup: Arc::from(lookup),
        }
    }

    /// The system resolver.
    #[must_use]
    pub fn system() -> GuardedResolver {
        GuardedResolver::new(Box::new(system_lookup))
    }

    /// The public addresses of `host`, with port 0 (the connector sets the URL's port).
    ///
    /// # Errors
    ///
    /// The lookup's error, or `PrivateAddressError` when no public address is left.
    pub fn resolve_now(&self, host: &str) -> Result<Vec<SocketAddr>, BoxError> {
        let addrs: Vec<SocketAddr> = (self.lookup)(host)
            .map_err(|_| LookupError)?
            .into_iter()
            .filter(|&ip| is_global_unicast(ip))
            .map(|ip| SocketAddr::new(ip, 0))
            .collect();
        if addrs.is_empty() {
            return Err(Box::new(PrivateAddressError));
        }
        Ok(addrs)
    }
}

fn system_lookup(host: &str) -> io::Result<Vec<IpAddr>> {
    Ok((host, 0).to_socket_addrs()?.map(|addr| addr.ip()).collect())
}

impl Resolve for GuardedResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let this = self.clone();
        let host = name.as_str().to_owned();
        Box::pin(async move {
            // The lookup blocks, so it runs off the client's runtime thread.
            let addrs = tokio::task::spawn_blocking(move || this.resolve_now(&host))
                .await
                .map_err(|_| -> BoxError { Box::new(LookupError) })??;
            Ok(Box::new(addrs.into_iter()) as Addrs)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn is_private_error(err: &(dyn Error + Send + Sync + 'static)) -> bool {
        err.downcast_ref::<PrivateAddressError>().is_some()
    }

    #[test]
    fn dom_price_provider_ac10_rebinding() {
        let calls = AtomicUsize::new(0);
        let resolver = GuardedResolver::new(Box::new(move |_host: &str| {
            Ok(match calls.fetch_add(1, Ordering::SeqCst) {
                0 => vec![ip("93.184.216.34")],
                _ => vec![ip("127.0.0.1")],
            })
        }));
        let first = resolver.resolve_now("api.example.com").unwrap();
        assert_eq!(first, vec![SocketAddr::new(ip("93.184.216.34"), 0)]);
        let second = resolver.resolve_now("api.example.com").unwrap_err();
        assert!(is_private_error(&*second));
    }

    #[test]
    fn dom_price_provider_ac10_resolver_filters_before_connect() {
        let resolver = GuardedResolver::new(Box::new(|_host: &str| Ok(vec![ip("10.0.0.5")])));
        let err = resolver.resolve_now("api.example.com").unwrap_err();
        assert!(is_private_error(&*err));

        // A mixed answer keeps only the public address.
        let resolver = GuardedResolver::new(Box::new(|_host: &str| {
            Ok(vec![ip("127.0.0.1"), ip("2606:4700::1111"), ip("fd00::1")])
        }));
        assert_eq!(
            resolver.resolve_now("api.example.com").unwrap(),
            vec![SocketAddr::new(ip("2606:4700::1111"), 0)]
        );
    }

    #[test]
    fn a_failed_lookup_is_not_a_private_address() {
        let resolver = GuardedResolver::new(Box::new(|_host: &str| {
            Err(io::Error::new(io::ErrorKind::NotFound, "no such host"))
        }));
        let err = resolver.resolve_now("api.example.com").unwrap_err();
        assert!(!is_private_error(&*err));
        assert!(err.downcast_ref::<LookupError>().is_some());
    }

    #[test]
    fn dom_price_provider_ac10_resolve_through_reqwest_trait() {
        let resolver = GuardedResolver::new(Box::new(|_host: &str| Ok(vec![ip("192.168.1.10")])));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let name: Name = "api.example.com".parse().unwrap();
        let result = runtime.block_on(resolver.resolve(name));
        let Err(err) = result else {
            panic!("a private address must not resolve");
        };
        assert!(is_private_error(&*err));
    }
}
