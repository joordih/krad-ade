use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ArtifactId(String);

impl ArtifactId {
    #[must_use]
    pub const fn new(id: String) -> Self {
        Self(id)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageHostError {
    Empty,
    NotAHost,
}

impl fmt::Display for ImageHostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "Enter a host",
            Self::NotAHost => "Use a bare lowercase host name, such as cdn.example.com",
        })
    }
}

impl std::error::Error for ImageHostError {}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(as = "String"))]
#[serde(try_from = "String", into = "String")]
pub struct ImageHost(String);

impl ImageHost {
    /// # Errors
    /// Returns an error when the text is empty or is not a bare lowercase host name.
    pub fn parse(text: &str) -> Result<Self, ImageHostError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(ImageHostError::Empty);
        }
        let label = |part: &str| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        if !text.split('.').all(label) {
            return Err(ImageHostError::NotAHost);
        }
        Ok(Self(text.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for ImageHost {
    type Err = ImageHostError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl TryFrom<String> for ImageHost {
    type Error = ImageHostError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

impl From<ImageHost> for String {
    fn from(host: ImageHost) -> Self {
        host.0
    }
}

impl fmt::Display for ImageHost {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

pub(crate) fn lenient_image_hosts<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<ImageHost>, D::Error> {
    let hosts: Vec<String> = Vec::deserialize(deserializer)?;
    let mut kept: Vec<ImageHost> = Vec::with_capacity(hosts.len());
    for host in hosts.iter().filter_map(|host| ImageHost::parse(host).ok()) {
        if !kept.contains(&host) {
            kept.push(host);
        }
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_host_is_a_bare_lowercase_name() {
        for host in [
            "cdn.example.com",
            "localhost",
            "127.0.0.1",
            "images-1.example",
        ] {
            let parsed = ImageHost::parse(host).unwrap_or_else(|_| unreachable!("{host}"));
            assert_eq!(parsed.as_str(), host);
        }
        for host in [
            "",
            " ",
            "https://cdn.example.com",
            "cdn.example.com/logo.png",
            "cdn.example.com:443",
            "CDN.example.com",
            "cdn_example.com",
            "cdn..example.com",
            "-cdn.example.com",
            "cdn.example.com-",
            "cdn example.com",
        ] {
            assert!(ImageHost::parse(host).is_err(), "{host}");
        }
    }
}
