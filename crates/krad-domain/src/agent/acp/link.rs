use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

const REDACTED_URL: &str = "[REDACTED]";
const HTTPS_PREFIX: &str = "https://";
const HTTP_PREFIX: &str = "http://";
const LOOPBACK_HOST: &str = "localhost";
const HEX_PREFIX: &str = "0x";
const UPPER_HEX_PREFIX: &str = "0X";

struct Authority {
    host: String,
    bracketed: bool,
}

fn is_port(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit()) && text.parse::<u16>().is_ok()
}

fn reads_as_address(host: &str) -> bool {
    let last = host.rsplit('.').next().unwrap_or(host);
    let hex = last
        .strip_prefix(HEX_PREFIX)
        .or_else(|| last.strip_prefix(UPPER_HEX_PREFIX))
        .is_some_and(|digits| digits.bytes().all(|byte| byte.is_ascii_hexdigit()));
    hex || last.bytes().all(|byte| byte.is_ascii_digit())
}

fn split_authority(authority: &str) -> Option<Authority> {
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let (inside, after) = rest.split_once(']')?;
        if inside.is_empty() {
            return None;
        }
        match after {
            "" => {}
            port => {
                port.strip_prefix(':').filter(|port| is_port(port))?;
            }
        }
        return Some(Authority {
            host: inside.to_owned(),
            bracketed: true,
        });
    }
    if authority.contains(['[', ']']) {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if host.contains(':') || !is_port(port) {
                return None;
            }
            host
        }
        None => authority,
    };
    if host.is_empty()
        || host.starts_with('.')
        || host.ends_with('.')
        || host.split('.').any(str::is_empty)
        || !host
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.'))
        || (reads_as_address(host) && host.parse::<Ipv4Addr>().is_err())
    {
        return None;
    }
    Some(Authority {
        host: host.to_owned(),
        bracketed: false,
    })
}

fn loopback(authority: &Authority) -> Option<bool> {
    if authority.bracketed {
        let address = authority.host.parse::<Ipv6Addr>().ok()?;
        return Some(address.is_loopback());
    }
    if let Ok(address) = authority.host.parse::<Ipv4Addr>() {
        return Some(address.is_loopback());
    }
    Some(authority.host.eq_ignore_ascii_case(LOOPBACK_HOST))
}

fn safe_host(text: &str) -> Option<String> {
    if text.is_empty() || !text.chars().all(|ch| ch.is_ascii_graphic()) {
        return None;
    }
    let lowered = text.to_ascii_lowercase();
    let (secure, rest) = if lowered.starts_with(HTTPS_PREFIX) {
        (true, &text[HTTPS_PREFIX.len()..])
    } else if lowered.starts_with(HTTP_PREFIX) {
        (false, &text[HTTP_PREFIX.len()..])
    } else {
        return None;
    };
    let authority = rest.find(['/', '?', '#']).map_or(rest, |end| &rest[..end]);
    let authority = split_authority(authority)?;
    let loopback = loopback(&authority)?;
    if !secure && !loopback {
        return None;
    }
    Some(if authority.bracketed {
        format!("[{}]", authority.host)
    } else {
        authority.host
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcpLinkUrlError;

impl fmt::Display for AcpLinkUrlError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the link is not safe to open")
    }
}

impl std::error::Error for AcpLinkUrlError {}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(as = "String"))]
#[serde(try_from = "String", into = "String")]
pub struct AcpLinkUrl {
    url: String,
    host: String,
}

impl AcpLinkUrl {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.url
    }

    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }
}

impl TryFrom<String> for AcpLinkUrl {
    type Error = AcpLinkUrlError;

    fn try_from(url: String) -> Result<Self, Self::Error> {
        let host = safe_host(&url).ok_or(AcpLinkUrlError)?;
        Ok(Self { url, host })
    }
}

impl FromStr for AcpLinkUrl {
    type Err = AcpLinkUrlError;

    fn from_str(url: &str) -> Result<Self, Self::Err> {
        Self::try_from(url.to_owned())
    }
}

impl From<AcpLinkUrl> for String {
    fn from(link: AcpLinkUrl) -> Self {
        link.url
    }
}

impl fmt::Debug for AcpLinkUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTED_URL)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_secure_or_loopback_http_links_without_credentials_are_kept() {
        assert!(safe_host("https://login.example.test/connect?token=abc").is_some());
        for local in [
            "http://localhost:3000/callback",
            "http://127.0.0.1:3000/x",
            "http://[::1]:3000/x",
        ] {
            let target = safe_host(local);
            assert!(target.is_some(), "{local}");
        }
        let target = safe_host("https://xn--bcher-kva.example/x")
            .unwrap_or_else(|| unreachable!("a punycode host is kept"));
        assert_eq!(target, "xn--bcher-kva.example");
        for bad in [
            "http://example.test/x",
            "http://127.evil.com/x",
            "http://127.example.com:80/x",
            "http://localhost.evil.com/x",
            "https://user:secret@example.test/x",
            "https://user@example.test/x",
            "ftp://example.test/x",
            "javascript:alert(1)",
            "https://example.test/a b",
            "https://",
            "https:///x",
            "https://example..test/x",
            "https://example.test:notaport/x",
            "https://example.test:70000/x",
            "https://example.test:/x",
            "https://example.test:+443/x",
            "https://[::1]:+443/x",
            "https://2130706433/x",
            "https://127.1/x",
            "https://256.1.1.1/x",
            "https://example.0x7f/x",
            "https://[::1/x",
            "https://[gg::1]/x",
            "https://example.test\\x",
            "https://example.test/\u{0007}",
            "https://example.test/\u{202e}x",
            "https://ex\u{00e4}mple.test/x",
        ] {
            assert!(safe_host(bad).is_none(), "{bad}");
        }
        assert!(safe_host("http://127.0.0.1:65535/x").is_some());
        assert!(safe_host("http://127.0.0.1:65536/x").is_none());
    }

    #[test]
    fn a_link_read_from_another_runtime_is_checked_and_tells_its_own_host() {
        let link = serde_json::from_str::<AcpLinkUrl>(r#""https://[::1]:3000/x""#)
            .unwrap_or_else(|error| unreachable!("a safe link reads: {error}"));
        assert_eq!(link.host(), "[::1]");
        for bad in [
            r#""file:///etc/hosts""#,
            r#""https://good.test@evil.test/x""#,
        ] {
            assert!(serde_json::from_str::<AcpLinkUrl>(bad).is_err(), "{bad}");
        }
    }
}
