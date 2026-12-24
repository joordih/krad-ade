use super::wire::{Approval, Mode, Policy, Sandbox, SandboxMode};
use super::*;
use crate::live::responder::CodexAsk;
use crate::Runner;
use serde_json::json;
use std::path::PathBuf;

#[test]
fn a_native_runner_is_the_windows_host_only_on_windows() {
    let runner = Runner::Native(PathBuf::from("codex"));
    assert_eq!(
        codex_host(&runner),
        if cfg!(windows) {
            CodexHost::NativeWindows
        } else {
            CodexHost::Other
        }
    );
    let wsl = Runner::Wsl {
        distro: "Ubuntu".to_owned(),
        program: "codex".to_owned(),
    };
    assert_eq!(codex_host(&wsl), CodexHost::Other);
}

#[test]
fn auto_approves_commands_and_file_changes_only_in_auto_on_native_windows() {
    let command = CodexAsk::Command {
        amendment: None,
        for_session: false,
        declinable: true,
    };
    assert!(auto_approve_ask(
        PermissionMode::Auto,
        CodexHost::NativeWindows,
        &command
    ));
    assert!(auto_approve_ask(
        PermissionMode::Auto,
        CodexHost::NativeWindows,
        &CodexAsk::FileChange
    ));
    assert!(!auto_approve_ask(
        PermissionMode::Auto,
        CodexHost::Other,
        &CodexAsk::FileChange
    ));
    assert!(!auto_approve_ask(
        PermissionMode::Auto,
        CodexHost::NativeWindows,
        &CodexAsk::UserInput {
            questions: Vec::new()
        }
    ));
    assert!(!auto_approve_ask(
        PermissionMode::AcceptEdits,
        CodexHost::NativeWindows,
        &CodexAsk::FileChange
    ));
    assert!(!auto_approve_ask(
        PermissionMode::Auto,
        CodexHost::NativeWindows,
        &CodexAsk::Permissions {
            requested: json!({})
        }
    ));
    assert!(!auto_approve_ask(
        PermissionMode::DontAsk,
        CodexHost::NativeWindows,
        &command
    ));
}

#[test]
fn permission_modes_become_approval_policies_and_sandboxes() {
    assert_eq!(
        policy(PermissionMode::Manual, true, CodexHost::Other),
        Policy {
            approval: Approval::Untrusted,
            sandbox: Sandbox::WorkspaceWrite {
                network_access: true
            },
            mode: Mode::Default,
        }
    );
    assert_eq!(
        policy(PermissionMode::Plan, false, CodexHost::Other).mode,
        Mode::Plan
    );
    assert_eq!(
        policy(PermissionMode::BypassPermissions, false, CodexHost::Other).sandbox,
        Sandbox::DangerFullAccess
    );
    assert_eq!(
        policy(PermissionMode::Auto, true, CodexHost::NativeWindows).approval,
        Approval::OnRequest
    );
    assert_eq!(
        policy(PermissionMode::Auto, true, CodexHost::Other).approval,
        Approval::Never
    );
    assert_eq!(
        policy(PermissionMode::DontAsk, true, CodexHost::NativeWindows).approval,
        Approval::Never
    );
    assert_eq!(
        serde_json::to_value(Sandbox::WorkspaceWrite {
            network_access: false
        })
        .unwrap_or_default(),
        json!({"type": "workspaceWrite", "networkAccess": false})
    );
    let approvals = [Approval::Untrusted, Approval::OnRequest, Approval::Never]
        .map(|approval| serde_json::to_value(approval).unwrap_or_default());
    assert_eq!(
        approvals,
        [json!("untrusted"), json!("on-request"), json!("never")]
    );
    let modes = [
        Sandbox::WorkspaceWrite {
            network_access: true,
        },
        Sandbox::ReadOnly {
            network_access: false,
        },
        Sandbox::DangerFullAccess,
    ]
    .map(|sandbox| serde_json::to_value(SandboxMode::from(sandbox)).unwrap_or_default());
    assert_eq!(
        modes,
        [
            json!("workspace-write"),
            json!("read-only"),
            json!("danger-full-access")
        ]
    );
}

#[test]
fn a_skill_call_becomes_a_skill_input_followed_by_its_arguments() {
    let skills = HashMap::from([("release".to_owned(), "/s/release/SKILL.md".to_owned())]);
    let called = serde_json::to_value(inputs("/release v2", &skills, &[])).unwrap_or_default();
    assert_eq!(
        called,
        json!([
            {"type": "text", "text": "$release v2", "text_elements": []},
            {"type": "skill", "name": "release", "path": "/s/release/SKILL.md"}
        ])
    );
    let plain = serde_json::to_value(inputs("/unknown thing", &skills, &[])).unwrap_or_default();
    assert_eq!(
        plain,
        json!([{"type": "text", "text": "/unknown thing", "text_elements": []}])
    );
}

#[test]
fn an_image_goes_as_a_local_image_the_app_server_reads() {
    let skills = HashMap::new();
    let images = ["/shots/1.png".to_owned()];
    assert_eq!(
        serde_json::to_value(inputs("What is it?", &skills, &images)).unwrap_or_default(),
        json!([
            {"type": "text", "text": "What is it?", "text_elements": []},
            {"type": "localImage", "path": "/shots/1.png"}
        ])
    );
    assert_eq!(
        serde_json::to_value(inputs("", &skills, &images)).unwrap_or_default(),
        json!([{"type": "localImage", "path": "/shots/1.png"}])
    );
}

#[test]
fn a_thread_not_found_refusal_reads_as_a_missing_thread() {
    assert!(missing_thread(&CodexError::Refused(
        "thread not found: 01a1".to_owned()
    )));
    assert!(!missing_thread(&CodexError::Gone));
}

#[test]
fn thread_opened_reads_optional_policy_fields() {
    let with_policy: Result<ThreadOpened, _> = serde_json::from_value(json!({
        "thread": {"id": "01a1"},
        "approvalPolicy": "on-request",
        "sandbox": {"type": "workspaceWrite"}
    }));
    let without_policy: Result<ThreadOpened, _> =
        serde_json::from_value(json!({"thread": {"id": "01a1"}}));
    let Ok(opened) = with_policy else {
        unreachable!("the policy fields read");
    };
    assert_eq!(opened.approval_policy, Some(json!("on-request")));
    assert_eq!(opened.sandbox, Some(json!({"type": "workspaceWrite"})));
    let Ok(opened) = without_policy else {
        unreachable!("the omitted policy fields read");
    };
    assert!(opened.approval_policy.is_none());
    assert!(opened.sandbox.is_none());
}
