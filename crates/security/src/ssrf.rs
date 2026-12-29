use domain::{DomainError, DomainResult};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::Url;

/// Validates outbound crawler URLs to prevent SSRF against localhost, RFC 1918 networks,
/// link-local addresses, and cloud metadata services (e.g. 169.254.169.254).
pub fn validate_public_url(raw: &str) -> DomainResult<Url> {
    let url = Url::parse(raw.trim())
        .map_err(|e| DomainError::Security(format!("invalid URL '{raw}': {e}")))?;

    match url.scheme() {
        "http" | "https" => {}
        other => {
            return Err(DomainError::Security(format!(
                "blocked URL scheme '{other}': only http/https allowed"
            )));
        }
    }

    let host = url
        .host_str()
        .ok_or_else(|| DomainError::Security("URL missing host".into()))?
        .to_ascii_lowercase();

    if host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
    {
        return Err(DomainError::Security(format!(
            "blocked internal hostname '{host}'"
        )));
    }

    if let Ok(ip) = host.trim_matches(|c| c == '[' || c == ']').parse::<IpAddr>() {
        if is_blocked_ip(ip) {
            return Err(DomainError::Security(format!(
                "blocked private or reserved IP address '{ip}'"
            )));
        }
    }

    Ok(url)
}

pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_ipv4(v4),
        IpAddr::V6(v6) => is_blocked_ipv6(v6),
    }
}

fn is_blocked_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        // CGNAT 100.64.0.0/10
        || (octets[0] == 100 && (64..=127).contains(&octets[1]))
        // 0.0.0.0/8
        || octets[0] == 0
}

fn is_blocked_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        return is_blocked_ipv4(mapped);
    }
    let seg0 = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // Unique local fc00::/7
        || (seg0 & 0xfe00) == 0xfc00
        // Link-local fe80::/10
        || (seg0 & 0xffc0) == 0xfe80
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_public_http_and_https() {
        assert!(validate_public_url("https://example.com/about").is_ok());
        assert!(validate_public_url("http://93.184.216.34/").is_ok());
    }

    #[test]
    fn blocks_ssrf_targets() {
        for bad in [
            "file:///etc/passwd",
            "ftp://example.com/file",
            "http://localhost:8080/admin",
            "http://127.0.0.1/secret",
            "http://169.254.169.254/latest/meta-data/",
            "http://10.0.0.5/",
            "http://192.168.1.1/",
            "http://172.16.0.1/",
            "http://100.64.0.1/",
            "http://[::1]/",
            "http://metadata.google.internal/",
            "http://[::ffff:169.254.169.254]/",
        ] {
            assert!(
                validate_public_url(bad).is_err(),
                "expected SSRF block for {bad}"
            );
        }
    }
}
