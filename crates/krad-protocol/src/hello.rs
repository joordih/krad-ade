use krad_domain::{Pairing, PairingPermissions};
use serde::{Deserialize, Serialize};

use crate::command::{ErrorCode, Reply};
use crate::ids::{ProtocolRevision, ProtocolVersion, RequestId};

const OTHER_VERSION: &str = "this runtime speaks another major version of the protocol";
const OLDER_REVISION: &str = "this runtime needs a newer client of the protocol";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct RuntimeRun(pub u64);

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Hello {
    pub protocol: ProtocolVersion,
    #[serde(default, skip_serializing_if = "ProtocolRevision::is_unset")]
    pub revision: ProtocolRevision,
    pub build: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairing: Option<Pairing>,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Welcome {
    pub protocol: ProtocolVersion,
    #[serde(default, skip_serializing_if = "ProtocolRevision::is_unset")]
    pub revision: ProtocolRevision,
    #[serde(default, skip_serializing_if = "ProtocolRevision::is_unset")]
    pub min_revision: ProtocolRevision,
    pub build: String,
    pub run: RuntimeRun,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<PairingPermissions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_request: Option<RequestId>,
}

impl Hello {
    #[must_use]
    pub fn new(build: &str) -> Self {
        Self {
            protocol: ProtocolVersion::CURRENT,
            revision: ProtocolRevision::CURRENT,
            build: build.to_owned(),
            pairing: None,
        }
    }

    #[must_use]
    pub fn paired(build: &str, pairing: Pairing) -> Self {
        Self {
            pairing: Some(pairing),
            ..Self::new(build)
        }
    }

    /// # Errors
    ///
    /// Refuses with `unsupported` when the client speaks another major version, or a revision
    /// older than the one this runtime needs.
    pub fn welcome(&self, build: &str, run: RuntimeRun) -> Result<Welcome, Reply> {
        self.welcome_from(build, run, ProtocolRevision::MIN)
    }

    fn welcome_from(
        &self,
        build: &str,
        run: RuntimeRun,
        min_revision: ProtocolRevision,
    ) -> Result<Welcome, Reply> {
        let refused = |message: &str| Reply::Refused {
            code: ErrorCode::Unsupported,
            message: message.to_owned(),
        };
        if self.protocol != ProtocolVersion::CURRENT {
            return Err(refused(OTHER_VERSION));
        }
        if !self.revision.is_unset() && self.revision < min_revision {
            return Err(refused(OLDER_REVISION));
        }
        Ok(Welcome {
            protocol: ProtocolVersion::CURRENT,
            revision: ProtocolRevision::CURRENT,
            min_revision,
            build: build.to_owned(),
            run,
            permissions: None,
            first_request: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUILD: &str = "0.3.3";

    #[test]
    fn a_client_of_the_same_major_version_is_welcomed_with_the_runtime_build_and_run() {
        let welcome = Hello::new("0.3.2").welcome(BUILD, RuntimeRun(7));
        assert_eq!(
            welcome,
            Ok(Welcome {
                protocol: ProtocolVersion::CURRENT,
                revision: ProtocolRevision::CURRENT,
                min_revision: ProtocolRevision::MIN,
                build: BUILD.to_owned(),
                run: RuntimeRun(7),
                permissions: None,
                first_request: None,
            })
        );
    }

    #[test]
    fn a_client_of_another_major_version_is_refused_as_unsupported() {
        let hello = Hello {
            protocol: ProtocolVersion(ProtocolVersion::CURRENT.0 + 1),
            revision: ProtocolRevision::CURRENT,
            build: BUILD.to_owned(),
            pairing: None,
        };
        assert!(matches!(
            hello.welcome(BUILD, RuntimeRun(1)),
            Err(Reply::Refused {
                code: ErrorCode::Unsupported,
                ..
            })
        ));
    }

    #[test]
    fn a_hello_from_a_newer_client_with_more_fields_still_reads() -> serde_json::Result<()> {
        let hello: Hello =
            serde_json::from_str(r#"{"protocol":1,"build":"0.9.0","features":["pairing"]}"#)?;
        assert_eq!(hello.protocol, ProtocolVersion::CURRENT);
        assert_eq!(hello.revision, ProtocolRevision(0));
        Ok(())
    }

    #[test]
    fn only_a_client_revision_below_the_minimum_is_refused() {
        let min = ProtocolRevision(3);
        let at = |revision| Hello {
            revision: ProtocolRevision(revision),
            ..Hello::new(BUILD)
        };
        assert!(at(0).welcome_from(BUILD, RuntimeRun(1), min).is_ok());
        assert!(at(3).welcome_from(BUILD, RuntimeRun(1), min).is_ok());
        assert!(at(8).welcome_from(BUILD, RuntimeRun(1), min).is_ok());
        assert_eq!(
            at(2).welcome_from(BUILD, RuntimeRun(1), min),
            Err(Reply::Refused {
                code: ErrorCode::Unsupported,
                message: OLDER_REVISION.to_owned(),
            })
        );
    }

    #[test]
    fn a_welcome_names_its_revisions_and_an_older_one_reads_as_zero() -> serde_json::Result<()> {
        let older: Welcome = serde_json::from_str(r#"{"protocol":1,"build":"0.3.0","run":4}"#)?;
        assert_eq!(older.revision, ProtocolRevision(0));
        assert_eq!(older.min_revision, ProtocolRevision(0));
        let current = Hello::new(BUILD).welcome(BUILD, RuntimeRun(4));
        let line = current
            .as_ref()
            .ok()
            .map(serde_json::to_string)
            .transpose()?;
        let expected = format!(
            r#"{{"protocol":1,"revision":{},"build":"0.3.3","run":4}}"#,
            ProtocolRevision::CURRENT.0
        );
        assert_eq!(line, Some(expected));
        Ok(())
    }
}
