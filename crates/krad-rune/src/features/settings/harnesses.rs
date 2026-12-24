use super::{
    card, defaults_rows, divider, edit_settings, heading_block, setting_row, Integration,
    IntegrationView, Model, HARNESS_MARK_BG, INTEGRATION_DETAIL,
};
use crate::{
    ui::widgets::{box_el, button, dot, BAD, GOOD, MUTED, SUB, WARNING},
    ui::widgets::{font, label, strip, WHITE},
    State,
};
use krad_domain::{AcpAgent, AcpAuthState, AgentPreset, HarnessHealth, OfferedTwin, SignIn};
use krad_protocol::{AcpAuthListing, GatewayState, HarnessCheck};
use rune::{col, El};

const LOGOUT_WARNING: &str = "Running chats of this agent may stop working.";
const ACP_EMPTY: &str = "No ACP agents configured.";
const THIS_COMPUTER: &str = "Agent CLIs Krad finds on PATH and starts in chats and terminals";
const SEPARATOR: &str = " · ";

pub(super) struct HarnessStatus {
    pub(super) detail: String,
    pub(super) state: &'static str,
    pub(super) dot_color: u32,
    pub(super) action: Option<(&'static str, bool)>,
}

pub(super) fn cli_status(m: &Model, preset: AgentPreset) -> HarnessStatus {
    match m.health_for(preset) {
        Some(HarnessCheck::Checking) => HarnessStatus {
            detail: "Checking PATH and version…".into(),
            state: "Checking",
            dot_color: MUTED,
            action: None,
        },
        Some(HarnessCheck::Done(HarnessHealth::Found { version, sign_in })) => {
            let ver = version.map_or_else(|| "installed".into(), |v| format!("v{v}"));
            let auth = match sign_in {
                SignIn::SignedIn => " · signed in",
                SignIn::SignedOut => " · signed out",
                SignIn::Unknown => "",
            };
            let twin = if preset == AgentPreset::ClaudeCode
                && m.settings.offered_twin == OfferedTwin::Acp
            {
                " · ACP twin"
            } else {
                ""
            };
            let too_old = version.is_some_and(|v| preset.setup().is_some_and(|s| v < s.minimum));
            let (state, dot_color, action) = if too_old {
                ("Update available", WARNING, Some(("Update", true)))
            } else if *sign_in == SignIn::SignedOut {
                ("Update available", WARNING, Some(("Check", false)))
            } else {
                ("Ready", GOOD, Some(("Check", false)))
            };
            HarnessStatus {
                detail: format!("{ver}{auth}{twin}"),
                state,
                dot_color,
                action,
            }
        }
        Some(HarnessCheck::Done(HarnessHealth::OffPath { .. })) => HarnessStatus {
            detail: "Found off PATH".into(),
            state: "Unreachable",
            dot_color: BAD,
            action: Some(("Check", false)),
        },
        Some(HarnessCheck::Done(HarnessHealth::Missing)) => HarnessStatus {
            detail: "Not found on PATH".into(),
            state: "Unreachable",
            dot_color: BAD,
            action: Some(("Check", false)),
        },
        None | Some(HarnessCheck::Forgotten) => HarnessStatus {
            detail: if m.checking_health {
                "Checking PATH and version…".into()
            } else {
                "Not checked yet".into()
            },
            state: if m.checking_health {
                "Checking"
            } else {
                "Unchecked"
            },
            dot_color: MUTED,
            action: (!m.checking_health).then_some(("Check", false)),
        },
    }
}

pub(super) fn gateway_status(m: &Model) -> HarnessStatus {
    match &m.gateway {
        GatewayState::Checking => HarnessStatus {
            detail: "Checking gateway endpoint…".into(),
            state: "Checking",
            dot_color: MUTED,
            action: None,
        },
        GatewayState::Ready { models, .. } => HarnessStatus {
            detail: format!("{} models available", models.len()),
            state: "Ready",
            dot_color: GOOD,
            action: Some(("Check", false)),
        },
        GatewayState::Failed { .. } => HarnessStatus {
            detail: "Endpoint unreachable".into(),
            state: "Unreachable",
            dot_color: BAD,
            action: Some(("Check", false)),
        },
        GatewayState::Unset => {
            let has_url = m.settings.gateway.url.is_some();
            let count = m.settings.gateway.models.len();
            let detail = if has_url {
                format!("Custom endpoint · {count} saved models")
            } else {
                "No custom endpoint configured".into()
            };
            HarnessStatus {
                detail,
                state: if has_url { "Unchecked" } else { "Unreachable" },
                dot_color: if has_url { MUTED } else { BAD },
                action: Some(("Check", false)),
            }
        }
    }
}

fn harness_row(
    index: usize,
    mark: &'static str,
    title: &'static str,
    status: &HarnessStatus,
    is_gateway: bool,
) -> El {
    let mut row_el = strip(14.)
        .min_h(68.)
        .py(14.)
        .child(
            box_el(28., 6., HARNESS_MARK_BG)
                .center()
                .child(label(mark, 12., WHITE).font(font(12., 600.))),
        )
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .child(label(title, 14., WHITE))
                .child(label(&status.detail, 13., MUTED).wrap()),
        )
        .child(
            strip(6.)
                .child(dot(status.dot_color))
                .child(label(status.state, 13., SUB)),
        );
    if let Some((action_label, primary)) = status.action {
        row_el = row_el.child(
            button(action_label, primary)
                .h(30.)
                .key(format!("harness-action-{index}"))
                .label(action_label)
                .role("button")
                .focusable(true)
                .on_press(move |s: &mut State| {
                    edit_settings(s, |model| {
                        if is_gateway {
                            model.request_gateway_check();
                        } else {
                            model.request_health_check();
                        }
                    });
                }),
        );
    }
    row_el
}

pub(super) fn integration_labels(view: &IntegrationView) -> (&'static str, &'static str, bool) {
    match view {
        IntegrationView::Unknown => ("Install", INTEGRATION_DETAIL, true),
        IntegrationView::Checking => ("Install", "Checking the installed krad skill…", false),
        IntegrationView::Installing => ("Installing…", INTEGRATION_DETAIL, false),
        IntegrationView::Known(Integration::Current) => (
            "Reinstall",
            "The krad skill is installed and current",
            false,
        ),
        IntegrationView::Known(Integration::Missing) => (
            "Install",
            "The krad skill is missing or outdated for an agent",
            true,
        ),
        IntegrationView::Known(Integration::Failed(_)) => {
            ("Retry", "The krad skill could not be installed", true)
        }
    }
}

fn auth_detail(listing: Option<&AcpAuthListing>) -> String {
    match listing {
        None => "Checking sign-in status…".to_owned(),
        Some(AcpAuthListing::Read { status: None, .. } | AcpAuthListing::Unknown) => String::new(),
        Some(AcpAuthListing::Read {
            status: Some(status),
            ..
        }) => {
            let state = match status.state {
                AcpAuthState::Authenticated => "Signed in",
                AcpAuthState::Unauthenticated => "Needs sign-in",
                AcpAuthState::NotRequired => "No sign-in needed",
                AcpAuthState::Unknown => "Sign-in state unknown",
            };
            let labels: Vec<&str> = status
                .accounts
                .iter()
                .map(|account| account.label.as_str())
                .collect();
            let detail = if labels.is_empty() {
                state.to_owned()
            } else {
                format!("{state}{SEPARATOR}{}", labels.join(", "))
            };
            detail
        }
        Some(AcpAuthListing::Failed { error }) => {
            format!("Could not read sign-in status: {error}")
        }
        Some(AcpAuthListing::NotInstalled) => "Not installed".to_owned(),
    }
}

fn auth_dot(listing: Option<&AcpAuthListing>) -> u32 {
    match listing {
        Some(AcpAuthListing::Read {
            status: Some(status),
            ..
        }) => match status.state {
            AcpAuthState::Authenticated | AcpAuthState::NotRequired => GOOD,
            AcpAuthState::Unauthenticated => BAD,
            AcpAuthState::Unknown => MUTED,
        },
        Some(AcpAuthListing::Failed { .. }) => BAD,
        _ => MUTED,
    }
}

fn acp_agent_row(m: &Model, agent: &AcpAgent) -> El {
    let id = agent.id;
    let listing = m.accounts.listed.get(&id);
    let detail = auth_detail(listing);
    let name = agent.display_name();
    let group = format!("acp-{}", id.as_str());
    let mut title = col()
        .grow(1.)
        .min_w(0.)
        .gap(2.)
        .child(label(&name, 14., WHITE).wrap());
    if !detail.is_empty() {
        title = title.child(label(&detail, 13., MUTED).wrap());
    }
    if m.accounts.confirming == Some(id) {
        title = title.child(label(LOGOUT_WARNING, 13., WARNING).wrap());
    }
    let mut row_el = strip(14.)
        .min_h(68.)
        .py(14.)
        .key(&group)
        .child(strip(6.).child(dot(auth_dot(listing))))
        .child(title);
    if m.accounts.confirming == Some(id) {
        row_el = row_el
            .child(
                button("Sign out", true)
                    .h(30.)
                    .key(format!("acp-logout-confirm-{}", id.as_str()))
                    .label("Sign out")
                    .role("button")
                    .focusable(true)
                    .on_press(move |s: &mut State| {
                        edit_settings(s, |model| model.confirm_logout(id));
                    }),
            )
            .child(
                button("Cancel", false)
                    .h(30.)
                    .key(format!("acp-logout-cancel-{}", id.as_str()))
                    .label("Cancel")
                    .role("button")
                    .focusable(true)
                    .on_press(|s: &mut State| {
                        edit_settings(s, |model| model.accounts.confirming = None);
                    }),
            );
    } else if m.accounts.can_sign_out(id) {
        row_el = row_el.child(
            button("Sign out", false)
                .h(30.)
                .key(format!("acp-logout-{}", id.as_str()))
                .label("Sign out")
                .role("button")
                .focusable(true)
                .on_press(move |s: &mut State| {
                    edit_settings(s, |model| model.accounts.confirming = Some(id));
                }),
        );
    }
    row_el
}

fn acp_agents_card(m: &Model) -> El {
    let agents = m.settings.acp.all_agents();
    let mut card = card();
    if agents.is_empty() {
        return card.child(label(ACP_EMPTY, 14., SUB).py(16.));
    }
    for (index, agent) in agents.iter().enumerate() {
        if index > 0 {
            card = card.child(divider());
        }
        card = card.child(acp_agent_row(m, agent));
    }
    card
}

pub(super) fn harnesses_view(m: &Model) -> El {
    let entries = [
        (
            "C",
            "Claude Code",
            cli_status(m, AgentPreset::ClaudeCode),
            false,
        ),
        ("X", "Codex", cli_status(m, AgentPreset::Codex), false),
        ("O", "opencode", cli_status(m, AgentPreset::Opencode), false),
        ("G", "Gateway", gateway_status(m), true),
    ];
    let subtitle = m.remote.as_ref().map_or_else(
        || THIS_COMPUTER.to_owned(),
        |(_, host)| format!("Agent CLIs Krad finds on PATH in {host}"),
    );
    let mut agents = card();
    for (index, (mark, title, status, is_gateway)) in entries.iter().enumerate() {
        if index > 0 {
            agents = agents.child(divider());
        }
        agents = agents.child(harness_row(index, mark, title, status, *is_gateway));
    }
    let (install_label, install_detail, install_primary) = integration_labels(&m.integration);
    let extras = card()
        .child(defaults_rows(m))
        .child(divider())
        .child(setting_row(
            "Agent integration",
            install_detail,
            button(install_label, install_primary)
                .h(30.)
                .key("agent-integration-action")
                .label(install_label)
                .role("button")
                .focusable(true)
                .on_press(|s: &mut State| {
                    edit_settings(s, Model::request_install_integration);
                }),
        ));
    col()
        .grow(1.)
        .min_w(0.)
        .child(heading_block("Harnesses", &subtitle))
        .child(
            col().gap(16.).child(agents).child(extras).child(
                col()
                    .gap(10.)
                    .child(label("ACP agents", 15., WHITE))
                    .child(acp_agents_card(m)),
            ),
        )
}
