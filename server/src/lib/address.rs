use super::finding::{Finding, Severity};
use super::hash::Hasher;
use actix_web::HttpRequest;
use std::net::{IpAddr, Ipv6Addr};

const FORWARDED_HEADER: &str = "X-Forwarded-For";

// Internet providers and phones change the address once in
// a while, so it's only suspicious if it keeps happening
const SUSPICIOUS_ADDRESSES: i64 = 4;

// The part of an IPv6 address that belongs to a home. The
// rest is changed by Windows every day for privacy
const IPV6_NETWORK_BITS: u32 = 64;

// The hash of the address that a request was sent from
#[derive(Debug, Clone, PartialEq)]
pub struct AddressHash {
    // A computer can use both of them at the same time, so they're compared separately
    pub family: &'static str,
    pub hash: String,
}

impl AddressHash {
    fn new(address: IpAddr, hasher: &Hasher) -> Self {
        let (family, value) = match address.to_canonical() {
            IpAddr::V4(address) => ("v4", address.to_string()),
            IpAddr::V6(address) => ("v6", get_network(address).to_string()),
        };

        return Self {
            family,
            hash: hasher.hash(family, &value),
        };
    }
}

fn get_network(address: Ipv6Addr) -> Ipv6Addr {
    let mask: u128 = u128::MAX << IPV6_NETWORK_BITS;
    return Ipv6Addr::from_bits(address.to_bits() & mask);
}

// The reverse proxies that are allowed to say what the real address is
#[derive(Debug, Default, Clone)]
pub struct TrustedProxies {
    proxies: Vec<IpAddr>,
}

impl TrustedProxies {
    // Parse a list of addresses with commas between them
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut proxies: Vec<IpAddr> = Vec::new();

        for address in text.split(',').map(str::trim) {
            if address.is_empty() {
                continue;
            }

            let address: IpAddr = address
                .parse()
                .map_err(|_| format!("{address} in TRUSTED_PROXIES is not an ip address"))?;
            proxies.push(address.to_canonical());
        }
        return Ok(Self { proxies });
    }

    fn contains(&self, address: IpAddr) -> bool {
        return self.proxies.contains(&address.to_canonical());
    }

    // Get the hash of the address of the user, or None if it isn't known
    pub fn get_address(&self, req: &HttpRequest, hasher: &Hasher) -> Option<AddressHash> {
        let peer: IpAddr = req.peer_addr()?.ip();

        let forwarded: Vec<&str> = req
            .headers()
            .get_all(FORWARDED_HEADER)
            .filter_map(|value| value.to_str().ok())
            .collect();
        let address: IpAddr = self.find_address(peer, &forwarded.join(","))?;
        return Some(AddressHash::new(address, hasher));
    }

    // Every proxy adds the address that it got the request from to the end. The user can
    // write anything in front of it, so only what our own proxies added is used
    fn find_address(&self, peer: IpAddr, forwarded: &str) -> Option<IpAddr> {
        if !self.contains(peer) {
            if is_unknown_proxy(peer, forwarded) {
                return None;
            }
            return Some(peer);
        }

        for address in forwarded.rsplit(',') {
            let address: IpAddr = address.trim().parse().ok()?;

            if !self.contains(address) {
                return Some(address);
            }
        }
        return None;
    }
}

// Whether this looks like a proxy that isn't in TRUSTED_PROXIES. Its
// address can't be used, because every player would have the same one
fn is_unknown_proxy(peer: IpAddr, forwarded: &str) -> bool {
    let peer: IpAddr = peer.to_canonical();
    let is_private: bool = match peer {
        IpAddr::V4(address) => address.is_private(),
        IpAddr::V6(address) => address.is_unique_local(),
    };

    return peer.is_loopback() || (is_private && !forwarded.is_empty());
}

// Check how many addresses were used in a session
pub fn check_address_count(count: i64) -> Option<Finding> {
    let severity: Severity = match count {
        SUSPICIOUS_ADDRESSES.. => Severity::Suspicious,
        2.. => Severity::Info,
        _ => return None,
    };

    return Some(Finding::new(
        "address_changed",
        severity,
        format!(
            "The ip address changed while the anti-cheat was running, and {count} were used so far. A VPN or a new connection can do this"
        ),
    ));
}

// Check how many other accounts use the same address right now
pub fn check_shared_address(accounts: i64) -> Option<Finding> {
    if accounts < 1 {
        return None;
    }

    return Some(Finding::new(
        "address_shared",
        Severity::Info,
        format!(
            "Other accounts that are using the same ip address right now: {accounts}. This is normal for people in the same home, school or LAN"
        ),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROXY: &str = "10.0.0.1";

    fn find(peer: &str, forwarded: &str) -> Option<String> {
        let proxies = TrustedProxies::parse(" 10.0.0.1, 10.0.0.2 ,").unwrap();
        let address = proxies.find_address(peer.parse().unwrap(), forwarded);
        return address.map(|address| address.to_string());
    }

    #[test]
    fn only_trusts_our_proxies() {
        assert_eq!(find("8.8.8.8", "1.1.1.1").as_deref(), Some("8.8.8.8"));
        assert_eq!(find(PROXY, "1.1.1.1").as_deref(), Some("1.1.1.1"));

        // The first address was written by the user
        let forwarded = "9.9.9.9, 1.1.1.1, 10.0.0.2";
        assert_eq!(find(PROXY, forwarded).as_deref(), Some("1.1.1.1"));
    }

    #[test]
    fn unknown_addresses() {
        assert_eq!(find(PROXY, ""), None);
        assert_eq!(find(PROXY, "1.1.1.1, unknown"), None);
        assert_eq!(find(PROXY, "10.0.0.2"), None);

        // A proxy on the same computer that wasn't configured
        assert_eq!(find("127.0.0.1", "1.1.1.1"), None);
        assert_eq!(find("::1", ""), None);
        assert_eq!(find("172.17.0.1", "1.1.1.1"), None);

        // Someone who plays in the same network as the server
        assert_eq!(find("192.168.0.5", "").as_deref(), Some("192.168.0.5"));
    }

    #[test]
    fn invalid_proxies() {
        assert!(TrustedProxies::parse("nginx").is_err());
        assert!(TrustedProxies::parse("").unwrap().proxies.is_empty());
    }

    #[test]
    fn privacy_addresses_are_the_same() {
        let hasher = Hasher::new([0; 32]);
        let hash = |address: &str| AddressHash::new(address.parse().unwrap(), &hasher);

        assert_eq!(hash("2001:db8:1:2:3::4"), hash("2001:db8:1:2:9:9:9:9"));
        assert_ne!(hash("2001:db8:1:2::4"), hash("2001:db8:1:3::4"));
        assert_eq!(hash("::ffff:1.2.3.4"), hash("1.2.3.4"));
        assert_ne!(hash("1.2.3.4"), hash("1.2.3.5"));
    }

    #[test]
    fn findings() {
        assert_eq!(check_address_count(1), None);
        assert_eq!(check_address_count(2).unwrap().severity, Severity::Info);

        let many = check_address_count(SUSPICIOUS_ADDRESSES).unwrap();
        assert_eq!(many.severity, Severity::Suspicious);

        assert_eq!(check_shared_address(0), None);
        assert_eq!(check_shared_address(9).unwrap().severity, Severity::Info);
    }
}
