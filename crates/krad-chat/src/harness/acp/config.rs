use agent_client_protocol_schema::v1::{
    InitialSessionConfigOption, SessionConfigBoolean, SessionConfigKind, SessionConfigOption,
    SessionConfigOptionValue, SessionConfigSelect, SessionConfigSelectOption,
    SessionConfigSelectOptions, SessionConfigValueId, SetSessionConfigOptionRequest,
};
use krad_domain::{AcpConfigCategory, AcpConfigOptionId, AcpConfigValue};

use super::ids::{config_category, config_option_id, config_value};

pub(super) fn category(option: &SessionConfigOption) -> Option<AcpConfigCategory> {
    option.category.as_ref().map(config_category)
}

pub(super) fn select_kind(option: &SessionConfigOption) -> Option<&SessionConfigSelect> {
    match &option.kind {
        SessionConfigKind::Select(select) => Some(select),
        _ => None,
    }
}

pub(super) fn boolean_kind(option: &SessionConfigOption) -> Option<&SessionConfigBoolean> {
    match &option.kind {
        SessionConfigKind::Boolean(boolean) => Some(boolean),
        _ => None,
    }
}

pub(super) fn choices(select: &SessionConfigSelect) -> Vec<&SessionConfigSelectOption> {
    match &select.options {
        SessionConfigSelectOptions::Ungrouped(options) => options.iter().collect(),
        SessionConfigSelectOptions::Grouped(groups) => groups
            .iter()
            .flat_map(|group| group.options.iter())
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn value(id: &SessionConfigValueId) -> AcpConfigValue {
    config_value(id)
}

pub(super) fn set_select(
    session_id: agent_client_protocol_schema::v1::SessionId,
    config_id: &AcpConfigOptionId,
    value: String,
) -> SetSessionConfigOptionRequest {
    SetSessionConfigOptionRequest::new(
        session_id,
        config_option_id(config_id),
        SessionConfigValueId::new(value),
    )
}

pub(super) fn set_boolean(
    session_id: agent_client_protocol_schema::v1::SessionId,
    config_id: &AcpConfigOptionId,
    value: bool,
) -> SetSessionConfigOptionRequest {
    let value: SessionConfigOptionValue = value.into();
    SetSessionConfigOptionRequest::new(session_id, config_option_id(config_id), value)
}

pub(super) fn initial_select(
    config_id: &AcpConfigOptionId,
    value: String,
) -> InitialSessionConfigOption {
    InitialSessionConfigOption::new(
        config_option_id(config_id),
        SessionConfigValueId::new(value),
    )
}

pub(super) fn initial_boolean(
    config_id: &AcpConfigOptionId,
    value: bool,
) -> InitialSessionConfigOption {
    let value: SessionConfigOptionValue = value.into();
    InitialSessionConfigOption::new(config_option_id(config_id), value)
}

pub(super) fn option_id(option: &SessionConfigOption) -> AcpConfigOptionId {
    super::ids::domain_config_option_id(&option.id)
}

pub(super) fn option_name(option: &SessionConfigOption) -> &str {
    &option.name
}

pub(super) fn option_description(option: &SessionConfigOption) -> Option<&str> {
    option.description.as_deref()
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{AcpConfigCategory, AcpConfigOptionId};
    use serde_json::json;

    fn response(value: serde_json::Value) -> Vec<SessionConfigOption> {
        serde_json::from_value::<agent_client_protocol_schema::v1::SetSessionConfigOptionResponse>(
            value,
        )
        .map_or_default(|response| response.config_options)
    }

    #[test]
    fn opencode_selects_read_with_their_category_and_grouped_options_flatten() {
        let options = response(json!({
            "configOptions": [
                {"id": "model", "name": "Model", "category": "model", "type": "select",
                 "currentValue": "opencode/big-pickle",
                 "options": [{"value": "opencode/big-pickle", "name": "opencode/Big Pickle"}]},
                {"id": "mode", "name": "Session Mode", "category": "mode", "type": "select",
                 "currentValue": "build",
                 "options": [{"group": "agents", "name": "Agents", "options": [
                     {"value": "build", "name": "Build"}, {"value": "plan", "name": "Plan"}]}]},
                {"id": "fast", "name": "Fast", "type": "boolean", "currentValue": true},
                {"id": "future", "name": "Future", "type": "colour", "currentValue": "red"}
            ]
        }));
        assert_eq!(options.len(), 3);
        assert_eq!(category(&options[0]), Some(AcpConfigCategory::Model));
        let select =
            select_kind(&options[1]).unwrap_or_else(|| unreachable!("the mode is a select"));
        let modes: Vec<String> = choices(select)
            .into_iter()
            .map(|choice| value(&choice.value).0)
            .collect();
        assert_eq!(modes, ["build", "plan"]);
        assert_eq!(
            boolean_kind(&options[2]).map(|option| option.current_value),
            Some(true)
        );
    }

    #[test]
    fn setting_a_select_or_a_boolean_sends_the_wire_shape_the_agent_expects() {
        let session = agent_client_protocol_schema::v1::SessionId::new("sess_1");
        let config = AcpConfigOptionId("effort".to_owned());
        let select = set_select(session.clone(), &config, "high".to_owned());
        assert_eq!(
            serde_json::to_value(&select).ok(),
            Some(json!({"sessionId": "sess_1", "configId": "effort", "value": "high"}))
        );
        let boolean = set_boolean(session, &config, true);
        assert_eq!(
            serde_json::to_value(&boolean).ok(),
            Some(
                json!({"sessionId": "sess_1", "configId": "effort", "type": "boolean", "value": true})
            )
        );
    }

    #[test]
    fn initial_config_values_have_the_set_config_option_shape_without_a_session() {
        let select = initial_select(&AcpConfigOptionId("model".to_owned()), "opus".to_owned());
        assert_eq!(
            serde_json::to_value(&select).ok(),
            Some(json!({"configId": "model", "value": "opus"}))
        );
        let boolean = initial_boolean(&AcpConfigOptionId("fast".to_owned()), true);
        assert_eq!(
            serde_json::to_value(&boolean).ok(),
            Some(json!({"configId": "fast", "type": "boolean", "value": true}))
        );
    }
}
