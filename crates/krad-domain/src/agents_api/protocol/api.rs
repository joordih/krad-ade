use crate::TargetCandidate;
use serde::{Deserialize, Serialize};
use std::fmt;

const VERSION_PREFIX: &str = "v";
const REVISION_PREFIX: &str = "r";
const UNSUPPORTED_VERSION: &str = "This app serves the agents API";
const UNSUPPORTED_REVISION: &str = "at least revision";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ApiVersion(pub u16);

pub const API_VERSION: ApiVersion = ApiVersion(1);
const FIRST_API_VERSION: ApiVersion = ApiVersion(1);

impl Default for ApiVersion {
    fn default() -> Self {
        FIRST_API_VERSION
    }
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{VERSION_PREFIX}{}", self.0)
    }
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ApiRevision(pub u32);

pub const API_REVISION: ApiRevision = ApiRevision(6);
pub const API_MIN_REVISION: ApiRevision = ApiRevision(0);

impl ApiRevision {
    #[must_use]
    pub const fn is_unset(&self) -> bool {
        self.0 == 0
    }
}

impl fmt::Display for ApiRevision {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{REVISION_PREFIX}{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServedApi {
    pub version: ApiVersion,
    pub revision: ApiRevision,
    pub min_revision: ApiRevision,
}

impl ServedApi {
    pub const CURRENT: Self = Self {
        version: API_VERSION,
        revision: API_REVISION,
        min_revision: API_MIN_REVISION,
    };

    #[must_use]
    pub fn refusal(&self, version: ApiVersion, revision: ApiRevision) -> Option<ApiError> {
        if version != self.version {
            return Some(ApiError::unsupported_version(version));
        }
        (!revision.is_unset() && revision < self.min_revision)
            .then(|| ApiError::unsupported_revision(*self, revision))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ApiInfo {
    pub api_version: ApiVersion,
    #[serde(default, skip_serializing_if = "ApiRevision::is_unset")]
    pub revision: ApiRevision,
    #[serde(default, skip_serializing_if = "ApiRevision::is_unset")]
    pub min_revision: ApiRevision,
    pub build: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "AgentsErrorCode"))]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Unauthorized,
    UnsupportedApiVersion,
    BadRequest,
    NotFound,
    Forbidden,
    Unsupported,
    Unavailable,
    Failed,
    NotOwned,
    Busy,
    WorktreeNotClean,
    SlowSubscriber,
    OutOfReach,
    Ambiguous,
    #[serde(other)]
    Unknown,
}

impl ErrorCode {
    pub const ALL: [Self; 14] = [
        Self::Unauthorized,
        Self::UnsupportedApiVersion,
        Self::BadRequest,
        Self::NotFound,
        Self::Forbidden,
        Self::Unsupported,
        Self::Unavailable,
        Self::Failed,
        Self::NotOwned,
        Self::Busy,
        Self::WorktreeNotClean,
        Self::SlowSubscriber,
        Self::OutOfReach,
        Self::Ambiguous,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unauthorized => "unauthorized",
            Self::UnsupportedApiVersion => "unsupported_api_version",
            Self::BadRequest => "bad_request",
            Self::NotFound => "not_found",
            Self::Forbidden => "forbidden",
            Self::Unsupported => "unsupported",
            Self::Unavailable => "unavailable",
            Self::Failed => "failed",
            Self::NotOwned => "not_owned",
            Self::Busy => "busy",
            Self::WorktreeNotClean => "worktree_not_clean",
            Self::SlowSubscriber => "slow_subscriber",
            Self::OutOfReach => "out_of_reach",
            Self::Ambiguous => "ambiguous",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<TargetCandidate>,
}

impl fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ApiError {}

impl ApiError {
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            candidates: Vec::new(),
        }
    }

    #[must_use]
    pub fn unsupported_version(asked: ApiVersion) -> Self {
        Self::new(
            ErrorCode::UnsupportedApiVersion,
            format!("{UNSUPPORTED_VERSION} {API_VERSION}, not {asked}"),
        )
    }

    #[must_use]
    pub fn unsupported_revision(served: ServedApi, asked: ApiRevision) -> Self {
        Self::new(
            ErrorCode::UnsupportedApiVersion,
            format!(
                "{UNSUPPORTED_VERSION} {} {UNSUPPORTED_REVISION} {}, not {asked}",
                served.version, served.min_revision
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_keep_their_names_on_the_wire() -> Result<(), serde_json::Error> {
        for code in ErrorCode::ALL {
            assert_eq!(serde_json::to_string(&code)?, format!("\"{code}\""));
            assert_eq!(
                serde_json::from_str::<ErrorCode>(&format!("\"{code}\""))?,
                code
            );
        }
        let error = ApiError::new(ErrorCode::NotFound, "No session 9");
        let line = r#"{"code":"not_found","message":"No session 9"}"#;
        assert_eq!(serde_json::to_string(&error)?, line);
        assert_eq!(serde_json::from_str::<ApiError>(line)?, error);
        Ok(())
    }

    #[test]
    fn a_caller_without_a_version_speaks_the_first_one() {
        assert_eq!(ApiVersion::default(), ApiVersion(1));
        assert_eq!(API_VERSION.to_string(), "v1");
        let refused = ApiError::unsupported_version(ApiVersion(2));
        assert_eq!(refused.code, ErrorCode::UnsupportedApiVersion);
        assert_eq!(refused.message, "This app serves the agents API v1, not v2");
    }

    #[test]
    fn a_newer_error_code_reads_as_unknown() -> Result<(), serde_json::Error> {
        assert_eq!(
            serde_json::from_str::<ErrorCode>("\"rate_limited\"")?,
            ErrorCode::Unknown
        );
        assert!(!ErrorCode::ALL.contains(&ErrorCode::Unknown));
        Ok(())
    }

    #[test]
    fn a_hello_without_revisions_reads_as_revision_zero() -> Result<(), serde_json::Error> {
        let line = r#"{"api_version":1,"build":"0.3.3","pid":48211}"#;
        let info: ApiInfo = serde_json::from_str(line)?;
        assert_eq!(info.revision, ApiRevision(0));
        assert_eq!(info.min_revision, ApiRevision(0));
        assert_eq!(serde_json::to_string(&info)?, line);
        Ok(())
    }

    #[test]
    fn a_hello_with_revisions_writes_them() -> Result<(), serde_json::Error> {
        let info = ApiInfo {
            api_version: API_VERSION,
            revision: ApiRevision(3),
            min_revision: ApiRevision(1),
            build: "0.3.3".to_owned(),
            pid: None,
        };
        let line = r#"{"api_version":1,"revision":3,"min_revision":1,"build":"0.3.3"}"#;
        assert_eq!(serde_json::to_string(&info)?, line);
        assert_eq!(serde_json::from_str::<ApiInfo>(line)?, info);
        Ok(())
    }

    #[test]
    fn only_a_revision_below_the_minimum_is_refused() {
        let served = ServedApi {
            version: API_VERSION,
            revision: ApiRevision(5),
            min_revision: ApiRevision(3),
        };
        assert_eq!(served.refusal(API_VERSION, ApiRevision(0)), None);
        assert_eq!(served.refusal(API_VERSION, ApiRevision(3)), None);
        assert_eq!(served.refusal(API_VERSION, ApiRevision(9)), None);
        assert_eq!(
            served.refusal(API_VERSION, ApiRevision(2)),
            Some(ApiError::new(
                ErrorCode::UnsupportedApiVersion,
                "This app serves the agents API v1 at least revision r3, not r2"
            ))
        );
        assert_eq!(
            served.refusal(ApiVersion(2), ApiRevision(5)),
            Some(ApiError::unsupported_version(ApiVersion(2)))
        );
    }
}
