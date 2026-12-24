use super::{AcpModeId, AcpModes};
use crate::permission_mode::PermissionMode;

const WORD_SEPARATORS: [char; 3] = ['-', '_', ' '];

impl AcpModeId {
    #[must_use]
    pub fn permission(&self) -> Option<PermissionMode> {
        let name = self.0.replace(WORD_SEPARATORS, "").to_ascii_lowercase();
        match name.as_str() {
            "default" | "manual" => Some(PermissionMode::Manual),
            "acceptedits" | "autoedit" | "autoaccept" => Some(PermissionMode::AcceptEdits),
            "plan" => Some(PermissionMode::Plan),
            "auto" => Some(PermissionMode::Auto),
            "dontask" => Some(PermissionMode::DontAsk),
            "bypasspermissions" | "bypass" | "yolo" => Some(PermissionMode::BypassPermissions),
            _ => None,
        }
    }
}

impl AcpModes {
    #[must_use]
    pub fn for_permission(&self, wanted: PermissionMode) -> Option<&AcpModeId> {
        self.available
            .iter()
            .map(|mode| &mode.id)
            .find(|id| id.permission() == Some(wanted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::AcpMode;

    fn modes(ids: &[&str]) -> AcpModes {
        AcpModes {
            current: AcpModeId(ids[0].to_owned()),
            available: ids
                .iter()
                .map(|&id| AcpMode {
                    id: AcpModeId(id.to_owned()),
                    name: id.to_owned(),
                    description: None,
                })
                .collect(),
        }
    }

    #[test]
    fn a_permission_finds_the_mode_each_agent_names_its_own_way() {
        for (ids, wanted, found) in [
            (
                &["default", "accept-edits", "auto", "plan"][..],
                PermissionMode::AcceptEdits,
                Some("accept-edits"),
            ),
            (
                &["default", "acceptEdits", "plan", "bypassPermissions"],
                PermissionMode::AcceptEdits,
                Some("acceptEdits"),
            ),
            (
                &["default", "autoEdit", "yolo"],
                PermissionMode::AcceptEdits,
                Some("autoEdit"),
            ),
            (
                &["default", "auto-accept", "plan", "dont-ask", "bypass"],
                PermissionMode::AcceptEdits,
                Some("auto-accept"),
            ),
            (
                &["default", "auto-accept", "plan", "dont-ask", "bypass"],
                PermissionMode::BypassPermissions,
                Some("bypass"),
            ),
            (&["build", "plan"], PermissionMode::Plan, Some("plan")),
        ] {
            let modes = modes(ids);
            let mode = modes.for_permission(wanted).map(|id| id.0.as_str());
            assert_eq!(mode, found, "{ids:?}");
        }
    }

    #[test]
    fn an_agent_without_the_mode_is_never_given_a_wider_one() {
        let modes = modes(&["default", "autoEdit", "yolo"]);
        assert_eq!(modes.for_permission(PermissionMode::Auto), None);
        assert_eq!(modes.for_permission(PermissionMode::Plan), None);
    }
}
