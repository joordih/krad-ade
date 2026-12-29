use super::Place;
use krad_domain::{
    AppEvent, EventRecord, ExtensionSettingValue as Value, Host as Machine, ReviewVerdict,
};
use krad_extensions::api::manifest::{SettingContribution, SettingKind};
use krad_extensions::api::protocol::{
    AppEvent as WireEvent, AppEventParams, EnvironmentInfo, HostInfo, ReviewVerdict as WireVerdict,
    SettingValue,
};
use krad_extensions::api::ApiVersion;

const WSL_SINCE: ApiVersion = ApiVersion::new(1, 3);

fn host_info(host: &Machine) -> HostInfo {
    match host {
        Machine::Local => HostInfo::Local,
        Machine::Ssh { destination } => HostInfo::Ssh {
            destination: destination.to_string(),
        },
        Machine::Wsl { distro } => HostInfo::Wsl {
            distro: distro.to_string(),
        },
        Machine::Extension { machine } => HostInfo::Machine {
            extension: machine.extension.clone(),
            host_kind: machine.kind.clone(),
            machine: machine.id.clone(),
            label: machine.label.clone(),
        },
    }
}

pub(super) fn environment_info(place: &Place, api: ApiVersion) -> Option<EnvironmentInfo> {
    if matches!(place.host, Machine::Wsl { .. }) && api < WSL_SINCE {
        return None;
    }
    Some(EnvironmentInfo {
        id: place.name.as_str().to_owned(),
        name: place.title.clone(),
        host: host_info(&place.host),
    })
}

pub(crate) fn value_of(setting: &SettingContribution, kept: Option<&Value>) -> Value {
    match (&setting.kind, kept) {
        (SettingKind::Text { .. }, Some(Value::Text(text))) => Value::Text(text.clone()),
        (SettingKind::Toggle { .. }, Some(Value::Toggle(on))) => Value::Toggle(*on),
        (SettingKind::Toggle { default }, _) => Value::Toggle(*default),
        (SettingKind::Number { .. }, Some(Value::Number(number))) => Value::Number(*number),
        (SettingKind::Number { default, .. }, _) => Value::Number(*default),
        (SettingKind::Choice { options, .. }, Some(Value::Text(text)))
            if options.iter().any(|option| option.value == *text) =>
        {
            Value::Text(text.clone())
        }
        (SettingKind::Text { default } | SettingKind::Choice { default, .. }, _) => {
            Value::Text(default.clone())
        }
    }
}

pub(super) fn setting_value(value: Value) -> SettingValue {
    match value {
        Value::Toggle(on) => SettingValue::Toggle(on),
        Value::Number(number) => SettingValue::Number(number),
        Value::Text(text) => SettingValue::Text(text),
    }
}

const fn verdict(verdict: ReviewVerdict) -> WireVerdict {
    match verdict {
        ReviewVerdict::Commented => WireVerdict::Commented,
        ReviewVerdict::Replied => WireVerdict::Replied,
        ReviewVerdict::Approved => WireVerdict::Approved,
    }
}

fn event(event: &AppEvent) -> Option<WireEvent> {
    Some(match event {
        AppEvent::AgentStarted { terminal, harness } => WireEvent::AgentStarted {
            terminal: terminal.as_u64().to_string(),
            harness: harness.map(|harness| harness.to_string()),
        },
        AppEvent::AgentWaiting { terminal } => WireEvent::AgentWaiting {
            terminal: terminal.as_u64().to_string(),
        },
        AppEvent::AgentFinished { terminal } => WireEvent::AgentFinished {
            terminal: terminal.as_u64().to_string(),
        },
        AppEvent::WorktreeCreated { from } => WireEvent::WorktreeCreated {
            from: from.as_u64().to_string(),
        },
        AppEvent::WorktreeRemoved => WireEvent::WorktreeRemoved,
        AppEvent::SessionOpened { session } => WireEvent::SessionOpened {
            session: session.as_u64().to_string(),
        },
        AppEvent::SessionClosed { session } => WireEvent::SessionClosed {
            session: session.as_u64().to_string(),
        },
        AppEvent::GitChanged => WireEvent::GitChanged,
        AppEvent::ReviewSent {
            merge_request,
            verdict: sent,
        } => WireEvent::ReviewSent {
            merge_request: merge_request.0,
            verdict: verdict(*sent),
        },
        AppEvent::CiFailed {
            merge_request,
            pipeline,
        } => WireEvent::CiFailed {
            merge_request: merge_request.0,
            pipeline: pipeline.0,
        },
        AppEvent::CiPassed {
            merge_request,
            pipeline,
        } => WireEvent::CiPassed {
            merge_request: merge_request.0,
            pipeline: pipeline.0,
        },
        AppEvent::MergeRequestOpened { merge_request } => WireEvent::MergeRequestOpened {
            merge_request: merge_request.0,
        },
        AppEvent::VariantsStarted { .. }
        | AppEvent::VariantsFinished { .. }
        | AppEvent::VariantWinnerChosen { .. }
        | AppEvent::Ping => return None,
    })
}

pub(super) fn app_event(record: &EventRecord) -> Option<AppEventParams> {
    Some(AppEventParams {
        version: record.api.0,
        environment: record.environment.as_str().to_owned(),
        group: record.group.map(|group| group.as_u64().to_string()),
        event: event(&record.event)?,
    })
}
