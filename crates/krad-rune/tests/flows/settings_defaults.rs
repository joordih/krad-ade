use super::*;
use crate::features::settings::SaveStatus;
use crate::features::settings::{
    adapter::{Loaded, Update},
    view, Access, HARNESSES,
};
use krad_domain::{
    AcpAgentId, Effort, EnvironmentName, GatewayModel, LoginPlace, PermissionMode, Vendor,
};
use krad_protocol::{AcpAuthListing, AcpAuthShown, GatewayState, HarnessSpot};
use rune::{Env, Runtime};

fn id(name: &str) -> ModelId {
    ModelId::parse(name).unwrap_or_else(|| unreachable!("{name} is a model id"))
}

fn offer(name: &str) -> ModelOffer {
    ModelOffer {
        value: name.to_owned(),
        name: model_label(name),
        ..ModelOffer::default()
    }
}

fn live(settings: Settings) -> Model {
    let mut model = Model::from_settings(Settings::default());
    model.pending.clear();
    model.apply(Update::Loaded(Box::new(Loaded {
        runners: krad_protocol::RunnersSnapshot::default(),
        settings,
        health: Vec::new(),
        gateway: GatewayState::Unset,
        models: Vec::new(),
        agents: Vec::new(),
    })));
    model
}

fn offered(harness: AgentPreset, models: Vec<ModelOffer>) -> Update {
    offered_on(Host::Local, harness, models)
}

fn offered_on(host: Host, harness: AgentPreset, models: Vec<ModelOffer>) -> Update {
    Update::Models(ListedModels {
        host,
        harness,
        models,
    })
}

fn auth_shown(agent: AcpAgentId, auth: AcpAuthListing) -> Update {
    let host = Host::Local;
    Update::AcpAuth(AcpAuthShown { host, agent, auth })
}

#[test]
fn a_remote_workspace_lists_the_models_and_accounts_of_its_own_host(
) -> Result<(), Box<dyn std::error::Error>> {
    let host = Host::Wsl {
        distro: "Ubuntu".parse()?,
    };
    let name = EnvironmentName::new("linux".into());
    let spot = HarnessSpot::at(name.clone(), None);
    let codex = AgentPreset::Codex;
    let mut model = live(Settings {
        default_harness: codex,
        ..Settings::default()
    });
    let agent = model
        .settings
        .acp
        .all_agents()
        .first()
        .ok_or("no agent")?
        .id;
    model.apply(offered(codex, vec![offer("here")]));
    model.select(HARNESSES);
    model.apply(auth_shown(agent, AcpAuthListing::NotInstalled));
    while model.take_action().is_some() {}

    model.look_at(Some((name, host.clone())));
    assert_eq!(model.model_offers(codex), []);
    assert_eq!(model.accounts.listed.get(&agent), None);
    let ask = Action::ListModels(spot.clone(), codex);
    let status = Action::AcpAuthStatus {
        spot: spot.clone(),
        agent,
    };
    assert_eq!(model.take_action(), Some(ask.clone()));
    assert_eq!(model.take_action(), Some(status.clone()));
    model.apply(Update::AcpAuthAnswered(
        HarnessSpot::default(),
        agent,
        Some(AcpAuthListing::NotInstalled),
    ));
    assert_eq!(model.accounts.listed.get(&agent), None);

    model.apply(Update::Agents(host.clone(), vec![codex]));
    assert_eq!(model.agents_here(), [codex]);
    assert_eq!(model.take_action(), Some(ask));
    assert_eq!(model.take_action(), Some(status));
    let auth = AcpAuthListing::Read {
        status: None,
        can_logout: true,
    };
    model.apply(offered_on(host.clone(), codex, vec![offer("there")]));
    model.apply(Update::AcpAuth(AcpAuthShown { host, agent, auth }));
    assert_eq!(model.model_offers(codex), [offer("there")]);
    model.confirm_logout(agent);
    assert_eq!(model.take_action(), Some(Action::AcpLogout { spot, agent }));

    model.look_at(None);
    assert_eq!(model.model_offers(codex), [offer("here")]);
    assert_eq!(model.accounts.listed.get(&agent), None);
    Ok(())
}

fn render(model: Model) -> Runtime<Model> {
    let mut rt = Runtime::new(
        model,
        |m, _| view(m),
        crate::WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

#[test]
fn new_chats_take_the_saved_chat_harness_or_fall_back_to_one_that_chats() {
    let mut settings = Settings {
        default_harness: AgentPreset::Codex,
        ..Settings::default()
    };
    assert_eq!(new_chat_harness(&settings, &[]), AgentPreset::Codex);
    let first_chat = chat_harnesses(&settings)
        .first()
        .copied()
        .unwrap_or(DEFAULT_CHAT_HARNESS);
    settings.default_harness = AgentPreset::Shell;
    assert_eq!(new_chat_harness(&settings, &[]), first_chat);
    settings.default_harness = AgentPreset::Antigravity;
    assert_eq!(new_chat_harness(&settings, &[]), first_chat);
    settings.default_harness = AgentPreset::Gateway;
    assert_eq!(new_chat_harness(&settings, &[]), AgentPreset::Gateway);
}

#[test]
fn new_chats_take_the_default_model_while_offered_and_keep_the_remembered_choice() {
    let mut settings = Settings::default();
    settings
        .model_preferences
        .defaults
        .insert(AgentPreset::ClaudeCode, id("opus"));
    settings.chat_defaults.insert(
        AgentPreset::ClaudeCode,
        ChatChoice {
            model: Some(id("haiku")),
            effort: Some(Effort::High),
            mode: Some(PermissionMode::Plan),
            agent_mode: None,
        },
    );
    let unlisted = new_chat_choice(&settings, AgentPreset::ClaudeCode, &[]);
    assert_eq!(unlisted.model, Some(id("opus")));
    assert_eq!(unlisted.effort, Some(Effort::High));
    assert_eq!(unlisted.mode, Some(PermissionMode::Plan));
    let offered = [offer("haiku"), offer("fable")];
    let fallback = new_chat_choice(&settings, AgentPreset::ClaudeCode, &offered);
    assert_eq!(fallback.model, Some(id("haiku")));
    let gone = new_chat_choice(&settings, AgentPreset::ClaudeCode, &[offer("fable")]);
    assert_eq!(gone.model, None);
    assert_eq!(
        new_chat_choice(&settings, AgentPreset::Codex, &[]),
        ChatChoice::default()
    );
}

#[test]
fn choices_stay_a_draft_and_only_the_applied_settings_reach_new_chats() -> Result<(), &'static str>
{
    let mut model = live(Settings {
        default_harness: AgentPreset::ClaudeCode,
        ..Settings::default()
    });
    model.choose_harness(AgentPreset::Codex);
    assert_eq!(
        model.take_action(),
        Some(Action::ListModels(
            HarnessSpot::default(),
            AgentPreset::Codex
        ))
    );
    model.apply(offered(
        AgentPreset::Codex,
        vec![offer("gpt-5.5"), offer("gpt-5.5-mini")],
    ));
    model.choose_model(Some(id("gpt-5.5")));
    assert_eq!(
        model
            .settings
            .model_preferences
            .default_for(AgentPreset::Codex),
        Some(&id("gpt-5.5"))
    );
    let before = model.new_chat_defaults(&[], |_| &[]);
    assert_eq!(before.harness, AgentPreset::ClaudeCode);
    assert_eq!(before.choice.model, None);
    assert!(model.save_status != SaveStatus::Confirmed);

    model.request_apply();
    let Some(Action::Save(sent)) = model.take_action() else {
        return Err("apply queues one save");
    };
    model.apply(Update::Saved(sent));
    assert!(model.save_status == SaveStatus::Confirmed);
    assert!(!model.dirty());
    let after = model.new_chat_defaults(&[], |_| &[]);
    assert_eq!(after.harness, AgentPreset::Codex);
    assert_eq!(after.choice.model, Some(id("gpt-5.5")));
    assert_eq!(
        saved_summary(&model),
        format!("Codex · {}", model_label("gpt-5.5"))
    );

    model.choose_model(None);
    assert!(model.save_status != SaveStatus::Confirmed);
    assert_eq!(
        model
            .settings
            .model_preferences
            .default_for(AgentPreset::Codex),
        None
    );
    Ok(())
}

#[test]
fn models_are_asked_once_per_harness_and_offers_fall_back_to_saved_or_gateway_lists() {
    let mut settings = Settings {
        default_harness: AgentPreset::ClaudeCode,
        ..Settings::default()
    };
    settings
        .harness_models
        .insert(AgentPreset::Opencode, vec![id("anthropic/opus")]);
    let mut model = live(settings);
    model.select(HARNESSES);
    assert_eq!(model.take_action(), Some(Action::IntegrationStatus));
    assert_eq!(
        model.take_action(),
        Some(Action::ListModels(
            HarnessSpot::default(),
            AgentPreset::ClaudeCode
        ))
    );
    for agent in model.settings.acp.all_agents() {
        assert_eq!(
            model.take_action(),
            Some(Action::AcpAuthStatus {
                spot: HarnessSpot::default(),
                agent: agent.id
            })
        );
        assert_eq!(model.take_action(), None);
        model.apply(auth_shown(
            agent.id,
            krad_protocol::AcpAuthListing::NotInstalled,
        ));
        model.apply(Update::AcpAuthAnswered(
            HarnessSpot::default(),
            agent.id,
            None,
        ));
    }
    model.request_models();
    assert_eq!(model.take_action(), None);
    model.apply(Update::Refused("No CLI".into()));
    model.request_models();
    assert_eq!(
        model.take_action(),
        Some(Action::ListModels(
            HarnessSpot::default(),
            AgentPreset::ClaudeCode
        ))
    );

    model.choose_harness(AgentPreset::Opencode);
    assert_eq!(model.take_action(), None);
    assert_eq!(
        model.model_offers(AgentPreset::Opencode),
        vec![offer("anthropic/opus")]
    );

    model.settings.gateway.models.push(id("fable"));
    model.apply(Update::Gateway(GatewayState::Ready {
        place: LoginPlace::Keyring,
        models: vec![GatewayModel {
            offer: offer("fable"),
            vendor: Vendor::default(),
        }],
    }));
    assert_eq!(
        model.model_offers(AgentPreset::Gateway),
        vec![offer("fable")]
    );
}

#[test]
fn read_only_closes_and_refuses_the_choosers() {
    let mut model = live(Settings::default());
    model.toggle_chooser(Chooser::Harness);
    assert_eq!(model.defaults.chooser, Some(Chooser::Harness));
    model.set_read_only("Profile in use · Read only");
    assert_eq!(model.defaults.chooser, None);
    model.toggle_chooser(Chooser::Model);
    assert_eq!(model.defaults.chooser, None);
    model.choose_harness(AgentPreset::Codex);
    assert_eq!(
        model.settings.default_harness,
        Settings::default().default_harness
    );
    assert_eq!(model.take_action(), None);
    assert!(matches!(model.access, Access::ReadOnly(_)));
}

#[test]
fn the_harnesses_page_renders_both_choosers_and_the_saved_state() {
    let mut model = live(Settings {
        default_harness: AgentPreset::ClaudeCode,
        ..Settings::default()
    });
    model.selected = HARNESSES;
    model.apply(offered(
        AgentPreset::ClaudeCode,
        vec![offer("opus"), offer("haiku")],
    ));
    let mut rt = render(model);
    assert!(rt.find("pref-default-harness").is_some());
    assert!(rt.find("pref-default-model").is_some());
    assert!(rt.find("pref-new-chat-saved").is_some());
    assert!(rt.find("default-options").is_none());
    assert!(rt.find("settings-status").is_none());

    rt.update(|m, _| m.toggle_chooser(Chooser::Harness));
    rt.frame(1. / 60.);
    assert!(rt.find("default-harness-option-0").is_some());
    assert!(rt.find("default-model-option-none").is_none());

    rt.update(|m, _| {
        m.toggle_chooser(Chooser::Model);
        m.choose_model(Some(id("sonnet")));
        m.toggle_chooser(Chooser::Model);
    });
    rt.frame(1. / 60.);
    assert!(rt.find("default-harness-option-0").is_none());
    assert!(rt.find("default-model-option-none").is_some());
    assert!(rt.find("default-model-option-kept").is_some());
    assert!(rt.find("default-model-option-0").is_some());
    assert!(rt.find("default-model-option-1").is_some());
    assert!(rt.find("settings-apply").is_some());

    rt.update(|m, _| {
        m.request_apply();
        while m.take_action().is_some() {}
        let saved = Box::new(m.settings.clone());
        m.apply(Update::Saved(saved));
    });
    rt.frame(1. / 60.);
    assert!(rt.find("settings-status").is_some());
    assert!(rt.find("settings-apply").is_none());
}

#[test]
fn the_default_selector_preserves_the_saved_adapter_in_one_provider_slot(
) -> Result<(), &'static str> {
    let mut model = Model::from_settings(Settings::default());
    let claude = AgentPreset::ClaudeCode;
    let adapter = AgentPreset::listed(&model.settings.acp.all_agents())
        .find(|agent| *agent != claude && agent.adapted_harness() == claude)
        .ok_or("missing Claude adapter")?;
    model.settings.default_harness = AgentPreset::Codex;
    model.defaults.agents.insert(Host::Local, vec![adapter]);
    assert!(harness_choices(&model).contains(&adapter));
    model.selected = HARNESSES;
    assert!(harness_choices(&model).contains(&adapter));
    for current in [adapter, claude] {
        model.settings.default_harness = current;
        for section in [super::super::GENERAL, HARNESSES] {
            model.selected = section;
            let choices = harness_choices(&model);
            let mut providers = HashSet::new();
            assert!(choices
                .iter()
                .all(|agent| providers.insert(agent.adapted_harness())));
            assert!(choices.contains(&current));
            assert_eq!(
                choices.contains(&AgentPreset::Shell),
                section == super::super::GENERAL
            );
        }
    }
    Ok(())
}
