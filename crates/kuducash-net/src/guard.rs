//! The address guard (DOM-PRICE-PROVIDER 5.1): providers reach only globally routable
//! unicast addresses.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// IPv4 ranges that aren't global unicast: every block of the IANA IPv4 Special-Purpose
/// Address Registry (also those marked globally reachable: stricter is allowed), plus
/// multicast.
const V4_REFUSED: [(Ipv4Addr, u8); 19] = [
    (Ipv4Addr::new(0, 0, 0, 0), 8),          // "this network"
    (Ipv4Addr::new(10, 0, 0, 0), 8),         // private
    (Ipv4Addr::new(100, 64, 0, 0), 10),      // shared address space (CGNAT)
    (Ipv4Addr::new(127, 0, 0, 0), 8),        // loopback
    (Ipv4Addr::new(169, 254, 0, 0), 16),     // link-local
    (Ipv4Addr::new(172, 16, 0, 0), 12),      // private
    (Ipv4Addr::new(192, 0, 0, 0), 24),       // IETF protocol assignments
    (Ipv4Addr::new(192, 0, 2, 0), 24),       // documentation (TEST-NET-1)
    (Ipv4Addr::new(192, 31, 196, 0), 24),    // AS112-v4
    (Ipv4Addr::new(192, 52, 193, 0), 24),    // AMT
    (Ipv4Addr::new(192, 88, 99, 0), 24),     // deprecated 6to4 relay anycast
    (Ipv4Addr::new(192, 168, 0, 0), 16),     // private
    (Ipv4Addr::new(192, 175, 48, 0), 24),    // direct delegation AS112 service
    (Ipv4Addr::new(198, 18, 0, 0), 15),      // benchmarking
    (Ipv4Addr::new(198, 51, 100, 0), 24),    // documentation (TEST-NET-2)
    (Ipv4Addr::new(203, 0, 113, 0), 24),     // documentation (TEST-NET-3)
    (Ipv4Addr::new(224, 0, 0, 0), 4),        // multicast
    (Ipv4Addr::new(240, 0, 0, 0), 4),        // reserved
    (Ipv4Addr::new(255, 255, 255, 255), 32), // limited broadcast (inside 240/4 too)
];

/// IPv6 ranges that aren't global unicast and embed no IPv4 address. Everything outside
/// `2000::/3`, the only block IANA allocates for global unicast, is refused as well.
const V6_REFUSED: [(Ipv6Addr, u8); 8] = [
    (Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 0), 23), // IETF protocol assignments (whole)
    (Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0), 32), // documentation
    (Ipv6Addr::new(0x2620, 0x4f, 0x8000, 0, 0, 0, 0, 0), 48), // direct delegation AS112
    (Ipv6Addr::new(0x3fff, 0, 0, 0, 0, 0, 0, 0), 20), // documentation
    (Ipv6Addr::new(0x5f00, 0, 0, 0, 0, 0, 0, 0), 16), // segment routing SIDs
    (Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0), 7),  // unique local
    (Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0), 10), // link-local
    (Ipv6Addr::new(0xfec0, 0, 0, 0, 0, 0, 0, 0), 10), // site-local
];

/// Whether `addr` is a globally routable unicast address: in no special-purpose range of
/// the IANA registries, not multicast or broadcast. IPv6 forms that embed an IPv4 address
/// are judged by that address.
#[must_use]
pub fn is_global_unicast(addr: IpAddr) -> bool {
    match addr {
        IpAddr::V4(v4) => is_global_v4(v4),
        IpAddr::V6(v6) => is_global_v6(v6),
    }
}

fn is_global_v4(addr: Ipv4Addr) -> bool {
    let bits = addr.to_bits();
    !V4_REFUSED
        .iter()
        .any(|&(net, len)| in_prefix(bits.into(), net.to_bits().into(), 32, len))
}

fn is_global_v6(addr: Ipv6Addr) -> bool {
    let bits = addr.to_bits();
    if bits <= 1 {
        // `::` (unspecified) and `::1` (loopback).
        return false;
    }
    if let Some(v4) = embedded_v4(bits) {
        return is_global_v4(v4);
    }
    let in_v6 = |net: Ipv6Addr, len: u8| in_prefix(bits, net.to_bits(), 128, len);
    in_v6(Ipv6Addr::new(0x2000, 0, 0, 0, 0, 0, 0, 0), 3)
        && !V6_REFUSED.iter().any(|&(net, len)| in_v6(net, len))
}

/// The IPv4 address embedded in an IPv4-mapped (`::ffff:0:0/96`), IPv4-compatible
/// (`::/96`), NAT64 (`64:ff9b::/96`, `64:ff9b:1::/48`) or 6to4 (`2002::/16`) address.
fn embedded_v4(bits: u128) -> Option<Ipv4Addr> {
    let in_v6 = |net: Ipv6Addr, len: u8| in_prefix(bits, net.to_bits(), 128, len);
    #[allow(clippy::cast_possible_truncation)] // keeps exactly the 32 bits wanted
    let low32 = Ipv4Addr::from_bits(bits as u32);
    if in_v6(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0, 0), 96)
        || in_v6(Ipv6Addr::UNSPECIFIED, 96)
        || in_v6(Ipv6Addr::new(0x64, 0xff9b, 0, 0, 0, 0, 0, 0), 96)
    {
        return Some(low32);
    }
    if in_v6(Ipv6Addr::new(0x64, 0xff9b, 1, 0, 0, 0, 0, 0), 48) {
        // Local-use NAT64 (RFC 8215): the IPv4 address's place depends on the local
        // prefix length, so it can't be judged; such an address is never global.
        return Some(Ipv4Addr::UNSPECIFIED);
    }
    if in_v6(Ipv6Addr::new(0x2002, 0, 0, 0, 0, 0, 0, 0), 16) {
        #[allow(clippy::cast_possible_truncation)] // bits 16–47 of the address
        return Some(Ipv4Addr::from_bits((bits >> 80) as u32));
    }
    None
}

/// Whether the first `len` of `width` bits of `bits` and `net` agree.
fn in_prefix(bits: u128, net: u128, width: u8, len: u8) -> bool {
    if len == 0 {
        return true;
    }
    let shift = u32::from(width - len);
    bits >> shift == net >> shift
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn dom_price_provider_ac10_refused_addresses() {
        let refused = [
            // The 17 addresses of AC10.
            "127.0.0.1",
            "10.0.0.5",
            "192.168.1.10",
            "169.254.169.254",
            "100.64.0.1",
            "0.1.2.3",
            "192.0.0.8",
            "198.18.0.1",
            "240.0.0.1",
            "::1",
            "fd00::1",
            "fec0::1",
            "::ffff:192.168.1.10",
            "::192.168.1.10",
            "64:ff9b::c0a8:10a",
            "2002:c0a8:010a::1",
            "0.0.0.0",
            // Multicast, broadcast, link-local and multicast IPv6.
            "224.0.0.1",
            "255.255.255.255",
            "fe80::1",
            "ff02::1",
            // More of the registries, and the edges of the ranges.
            "172.31.255.255",
            "100.127.255.255",
            "198.19.255.255",
            "203.0.113.7",
            "::",
            "2001:db8::1",
            "2001::1",
            "64:ff9b:1::1",
            "100::1",
            "::ffff:127.0.0.1",
        ];
        for addr in refused {
            assert!(!is_global_unicast(ip(addr)), "{addr} must be refused");
        }
        for addr in [
            "93.184.216.34",
            "2606:4700::1111",
            "::ffff:93.184.216.34",
            "64:ff9b::5db8:d822",
            "2002:5db8:d822::1",
            "8.8.8.8",
            "172.32.0.1",
        ] {
            assert!(is_global_unicast(ip(addr)), "{addr} must be allowed");
        }
    }
}
