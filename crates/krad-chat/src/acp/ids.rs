use agent_client_protocol_schema::v1;
use krad_domain::{
    AcpAuthMethodId, AcpConfigCategory, AcpConfigOptionId, AcpConfigValue, AcpModeId,
    AcpPermissionKind, AcpPermissionOptionId,
};

pub fn auth_method_id(id: AcpAuthMethodId) -> v1::AuthMethodId {
    v1::AuthMethodId::new(id.0)
}

pub fn domain_auth_method_id(id: &v1::AuthMethodId) -> AcpAuthMethodId {
    AcpAuthMethodId(id.0.to_string())
}

pub fn mode_id(id: &AcpModeId) -> v1::SessionModeId {
    v1::SessionModeId::new(id.0.as_str())
}

pub fn domain_mode_id(id: &v1::SessionModeId) -> AcpModeId {
    AcpModeId(id.0.to_string())
}

pub fn config_option_id(id: &AcpConfigOptionId) -> v1::SessionConfigId {
    v1::SessionConfigId::new(id.0.as_str())
}

pub fn domain_config_option_id(id: &v1::SessionConfigId) -> AcpConfigOptionId {
    AcpConfigOptionId(id.0.to_string())
}

pub fn config_value(id: &v1::SessionConfigValueId) -> AcpConfigValue {
    AcpConfigValue(id.0.to_string())
}

pub fn wire_permission_option_id(id: &AcpPermissionOptionId) -> v1::PermissionOptionId {
    v1::PermissionOptionId::new(id.0.as_str())
}

pub fn domain_permission_option_id(id: &v1::PermissionOptionId) -> AcpPermissionOptionId {
    AcpPermissionOptionId(id.0.to_string())
}

pub fn permission_kind(kind: v1::PermissionOptionKind) -> AcpPermissionKind {
    match kind {
        v1::PermissionOptionKind::AllowOnce => AcpPermissionKind::AllowOnce,
        v1::PermissionOptionKind::AllowAlways => AcpPermissionKind::AllowAlways,
        v1::PermissionOptionKind::RejectAlways => AcpPermissionKind::RejectAlways,
        _ => AcpPermissionKind::RejectOnce,
    }
}

pub fn config_category(category: &v1::SessionConfigOptionCategory) -> AcpConfigCategory {
    match category {
        v1::SessionConfigOptionCategory::Mode => AcpConfigCategory::Mode,
        v1::SessionConfigOptionCategory::Model => AcpConfigCategory::Model,
        v1::SessionConfigOptionCategory::ThoughtLevel => AcpConfigCategory::ThoughtLevel,
        v1::SessionConfigOptionCategory::ModelConfig => AcpConfigCategory::ModelConfig,
        _ => AcpConfigCategory::Other,
    }
}
