use axum::http::HeaderMap;
use ipnet::IpNet;
use std::net::IpAddr;

const MAX_FORWARDED_HOPS: usize = 16;
const MAX_FORWARDED_HEADER_BYTES: usize = 2_048;

/// Resolve the client address only when the TCP peer is explicitly trusted.
///
/// X-Forwarded-For is interpreted from right to left, walking through trusted
/// proxy hops until the first untrusted address. Malformed or oversized chains
/// safely fall back to the direct TCP peer.
pub fn resolve(peer: IpAddr, headers: &HeaderMap, trusted_proxies: &[IpNet]) -> IpAddr {
    let peer = normalize(peer);
    if !is_trusted(peer, trusted_proxies) {
        return peer;
    }

    let forwarded_values = headers.get_all("x-forwarded-for");
    let mut chain = Vec::new();
    let mut total_bytes = 0;

    for value in forwarded_values.iter() {
        let Ok(value) = value.to_str() else {
            return peer;
        };
        total_bytes += value.len();
        if total_bytes > MAX_FORWARDED_HEADER_BYTES {
            return peer;
        }

        for entry in value.split(',') {
            if chain.len() >= MAX_FORWARDED_HOPS {
                return peer;
            }
            let Ok(address) = entry.trim().parse::<IpAddr>() else {
                return peer;
            };
            chain.push(normalize(address));
        }
    }

    if chain.is_empty() {
        return peer;
    }

    let mut current = peer;
    for candidate in chain.into_iter().rev() {
        if !is_trusted(current, trusted_proxies) {
            break;
        }
        current = candidate;
    }

    current
}

fn is_trusted(address: IpAddr, trusted_proxies: &[IpNet]) -> bool {
    trusted_proxies
        .iter()
        .any(|network| network.contains(&address))
}

fn normalize(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V6(address) => address
            .to_ipv4_mapped()
            .map(IpAddr::V4)
            .unwrap_or(IpAddr::V6(address)),
        address => address,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use std::net::{Ipv4Addr, Ipv6Addr};

    fn networks(values: &[&str]) -> Vec<IpNet> {
        values
            .iter()
            .map(|value| value.parse().expect("valid trusted proxy network"))
            .collect()
    }

    #[test]
    fn ignores_forwarded_headers_from_untrusted_peers() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_static("203.0.113.99"));

        assert_eq!(
            resolve(
                "198.51.100.10".parse().unwrap(),
                &headers,
                &networks(&["10.0.0.0/8"])
            ),
            "198.51.100.10".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn resolves_client_ip_from_a_trusted_proxy() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_static("198.51.100.23"));

        assert_eq!(
            resolve(
                "10.0.0.5".parse().unwrap(),
                &headers,
                &networks(&["10.0.0.0/8"])
            ),
            "198.51.100.23".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn walks_multi_proxy_chain_from_the_right() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("198.51.100.23, 10.0.0.8"),
        );

        assert_eq!(
            resolve(
                "10.0.0.9".parse().unwrap(),
                &headers,
                &networks(&["10.0.0.0/8"])
            ),
            "198.51.100.23".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn ignores_spoofed_leftmost_addresses_before_the_real_client() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("203.0.113.99, 198.51.100.23"),
        );

        assert_eq!(
            resolve(
                "10.0.0.5".parse().unwrap(),
                &headers,
                &networks(&["10.0.0.0/8"])
            ),
            "198.51.100.23".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn malformed_or_oversized_forwarded_chains_fall_back_to_peer() {
        let peer = "10.0.0.5".parse::<IpAddr>().unwrap();
        let trusted = networks(&["10.0.0.0/8"]);
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("198.51.100.23, not-an-ip"),
        );
        assert_eq!(resolve(peer, &headers, &trusted), peer);

        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("198.51.100.1, 198.51.100.2, 198.51.100.3, 198.51.100.4, 198.51.100.5, 198.51.100.6, 198.51.100.7, 198.51.100.8, 198.51.100.9, 198.51.100.10, 198.51.100.11, 198.51.100.12, 198.51.100.13, 198.51.100.14, 198.51.100.15, 198.51.100.16, 198.51.100.17"),
        );
        assert_eq!(resolve(peer, &headers, &trusted), peer);
    }

    #[test]
    fn normalizes_ipv4_mapped_ipv6_peer_addresses() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_static("198.51.100.23"));

        assert_eq!(
            resolve(
                "::ffff:10.0.0.5".parse().unwrap(),
                &headers,
                &networks(&["10.0.0.0/8"])
            ),
            "198.51.100.23".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn does_not_use_the_rfc_forwarded_header() {
        let mut headers = HeaderMap::new();
        headers.insert("forwarded", HeaderValue::from_static("for=198.51.100.23"));

        assert_eq!(
            resolve(
                "10.0.0.5".parse().unwrap(),
                &headers,
                &networks(&["10.0.0.0/8"])
            ),
            "10.0.0.5".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn ip_network_matching_supports_ipv4_and_ipv6() {
        assert!(is_trusted(
            IpAddr::V4(Ipv4Addr::new(10, 2, 3, 4)),
            &networks(&["10.0.0.0/8"])
        ));
        assert!(is_trusted(
            IpAddr::V6("2001:db8::5".parse::<Ipv6Addr>().unwrap()),
            &networks(&["2001:db8::/32"])
        ));
    }
}
