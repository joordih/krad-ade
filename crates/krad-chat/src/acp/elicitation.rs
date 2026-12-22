use agent_client_protocol_schema::v1::{
    CreateElicitationResponse, ElicitationAcceptAction, ElicitationAction, ElicitationContentValue,
    ElicitationPropertySchema, ElicitationSchemaType, ElicitationScope,
};
use krad_domain::AcpLinkUrl;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;

const UNREADABLE_ITEMS_TYPE: &str = "_unreadable";
const UNUSED_TEXT_CONSTRAINTS: [&str; 2] = ["format", "pattern"];

pub(crate) fn cancelled() -> CreateElicitationResponse {
    CreateElicitationResponse::new(ElicitationAction::Cancel)
}

pub(crate) fn declined() -> CreateElicitationResponse {
    CreateElicitationResponse::new(ElicitationAction::Decline)
}

pub(crate) fn accepted(
    content: BTreeMap<String, ElicitationContentValue>,
) -> CreateElicitationResponse {
    CreateElicitationResponse::new(ElicitationAction::Accept(
        ElicitationAcceptAction::new().content(content),
    ))
}

pub(crate) fn accepted_without_content() -> CreateElicitationResponse {
    CreateElicitationResponse::new(ElicitationAction::Accept(ElicitationAcceptAction::new()))
}

const HTTPS_PREFIX: &str = "https://";
const HTTP_PREFIX: &str = "http://";
const LOOPBACK_HOST: &str = "localhost";

struct Authority {
    host: String,
    bracketed: bool,
}

fn split_authority(authority: &str) -> Option<Authority> {
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let (inside, after) = rest.split_once(']')?;
        if inside.is_empty() {
            return None;
        }
        match after {
            "" => {}
            port => {
                port.strip_prefix(':')?.parse::<u16>().ok()?;
            }
        }
        return Some(Authority {
            host: inside.to_owned(),
            bracketed: true,
        });
    }
    if authority.contains(['[', ']']) {
        return None;
    }
    let host = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if host.contains(':') || port.parse::<u16>().is_err() {
                return None;
            }
            host
        }
        None => authority,
    };
    if host.is_empty()
        || host.starts_with('.')
        || host.ends_with('.')
        || host.split('.').any(str::is_empty)
        || !host
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.'))
    {
        return None;
    }
    Some(Authority {
        host: host.to_owned(),
        bracketed: false,
    })
}

fn loopback(authority: &Authority) -> Option<bool> {
    if authority.bracketed {
        let address = authority.host.parse::<std::net::Ipv6Addr>().ok()?;
        return Some(address.is_loopback());
    }
    if let Ok(address) = authority.host.parse::<std::net::Ipv4Addr>() {
        return Some(address.is_loopback());
    }
    Some(authority.host.eq_ignore_ascii_case(LOOPBACK_HOST))
}

pub(crate) fn link_target(text: &str) -> Option<(AcpLinkUrl, String)> {
    if text.is_empty() || !text.chars().all(|ch| ch.is_ascii_graphic()) {
        return None;
    }
    let lowered = text.to_ascii_lowercase();
    let (secure, rest) = if lowered.starts_with(HTTPS_PREFIX) {
        (true, &text[HTTPS_PREFIX.len()..])
    } else if lowered.starts_with(HTTP_PREFIX) {
        (false, &text[HTTP_PREFIX.len()..])
    } else {
        return None;
    };
    let authority = rest.find(['/', '?', '#']).map_or(rest, |end| &rest[..end]);
    let authority = split_authority(authority)?;
    let loopback = loopback(&authority)?;
    if !secure && !loopback {
        return None;
    }
    let shown_host = if authority.bracketed {
        format!("[{}]", authority.host)
    } else {
        authority.host
    };
    Some((AcpLinkUrl::new(text), shown_host))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElicitationMode {
    Form,
    Url,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElicitationSchema {
    #[serde(rename = "type", default)]
    pub kind: ElicitationSchemaType,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub properties: ElicitationProperties,
    #[serde(default)]
    pub required: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ElicitationProperties(pub Vec<(String, ElicitationPropertySchema)>);

impl<'de> Deserialize<'de> for ElicitationProperties {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PropertiesVisitor;
        impl<'de> Visitor<'de> for PropertiesVisitor {
            type Value = ElicitationProperties;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object of elicitation properties")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut properties = Vec::new();
                while let Some((name, property)) = map.next_entry::<String, Value>()? {
                    let property = read_property(property).map_err(serde::de::Error::custom)?;
                    properties.push((name, property));
                }
                Ok(ElicitationProperties(properties))
            }
        }
        deserializer.deserialize_map(PropertiesVisitor)
    }
}

fn read_property(mut value: Value) -> Result<ElicitationPropertySchema, serde_json::Error> {
    if let Ok(property) = serde_json::from_value::<ElicitationPropertySchema>(value.clone()) {
        return Ok(property);
    }
    if let Some(map) = value.as_object_mut() {
        match map.get("type").and_then(Value::as_str) {
            Some("string") => {
                for constraint in UNUSED_TEXT_CONSTRAINTS {
                    map.remove(constraint);
                }
            }
            Some("array") => {
                let mut items = serde_json::Map::new();
                items.insert(
                    "type".to_owned(),
                    Value::String(UNREADABLE_ITEMS_TYPE.to_owned()),
                );
                map.insert("items".to_owned(), Value::Object(items));
            }
            _ => {}
        }
    }
    serde_json::from_value(value)
}

#[derive(Clone, Debug, PartialEq)]
pub struct CreateElicitationRequest {
    pub message: String,
    pub mode: ElicitationMode,
    pub requested_schema: ElicitationSchema,
    pub elicitation_id: Option<String>,
    pub url: Option<AcpLinkUrl>,
    pub scope: ElicitationScope,
}

impl<'de> Deserialize<'de> for CreateElicitationRequest {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        let map = value
            .as_object()
            .ok_or_else(|| serde::de::Error::custom("the elicitation request is not an object"))?;
        let message = map
            .get("message")
            .and_then(Value::as_str)
            .ok_or_else(|| serde::de::Error::missing_field("message"))?
            .to_owned();
        let scope = serde_json::from_value::<ElicitationScope>(value.clone())
            .map_err(serde::de::Error::custom)?;
        let mode = map
            .get("mode")
            .and_then(Value::as_str)
            .ok_or_else(|| serde::de::Error::missing_field("mode"))?;
        match mode {
            "form" => {
                let requested_schema = map
                    .get("requestedSchema")
                    .cloned()
                    .ok_or_else(|| serde::de::Error::missing_field("requestedSchema"))?;
                let requested_schema =
                    serde_json::from_value(requested_schema).map_err(serde::de::Error::custom)?;
                Ok(Self {
                    message,
                    mode: ElicitationMode::Form,
                    requested_schema,
                    elicitation_id: None,
                    url: None,
                    scope,
                })
            }
            "url" => {
                let elicitation_id = map
                    .get("elicitationId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| serde::de::Error::missing_field("elicitationId"))?
                    .to_owned();
                let url = map
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or_else(|| serde::de::Error::missing_field("url"))?;
                Ok(Self {
                    message,
                    mode: ElicitationMode::Url,
                    requested_schema: ElicitationSchema::default(),
                    elicitation_id: Some(elicitation_id),
                    url: Some(AcpLinkUrl::new(url)),
                    scope,
                })
            }
            other => Err(serde::de::Error::custom(format!(
                "unknown elicitation mode: {other}"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol_schema::v1::{
        self, CreateElicitationResponse, ElicitationAcceptAction, ElicitationAction,
        ElicitationContentValue, RequestId,
    };
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn a_form_request_keeps_the_property_order_and_reads_its_scope() {
        let request: Result<CreateElicitationRequest, _> = serde_json::from_str(
            r#"{
                "message": "Tell me what to build",
                "mode": "form",
                "sessionId": "sess_1",
                "toolCallId": "call_1",
                "requestedSchema": {
                    "type": "object",
                    "properties": {
                        "zebra": {"type": "string", "title": "Last"},
                        "alpha": {"type": "integer", "minimum": 1, "maximum": 5},
                        "future": {"type": "teleport", "title": "Future", "description": "Later", "minimum": 1}
                    },
                    "required": ["alpha"]
                }
            }"#,
        );
        let Ok(request) = request else {
            unreachable!("the elicitation request reads: {request:?}");
        };
        let ElicitationScope::Session(scope) = &request.scope else {
            unreachable!("the request is scoped to a session");
        };
        assert_eq!(scope.session_id, v1::SessionId::new("sess_1"));
        assert_eq!(
            scope.tool_call_id.as_ref().map(|id| id.0.as_ref()),
            Some("call_1")
        );
        let names: Vec<&str> = request
            .requested_schema
            .properties
            .0
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(names, ["zebra", "alpha", "future"]);
        assert_eq!(
            request.requested_schema.required,
            Some(vec!["alpha".to_owned()])
        );
        assert!(matches!(
            request.requested_schema.properties.0[2].1,
            ElicitationPropertySchema::Other(_)
        ));
    }

    #[test]
    fn a_request_for_a_session_and_a_request_scope_reads_either_id() {
        let asked: Result<CreateElicitationRequest, _> = serde_json::from_value(json!({
            "message": "Choose",
            "mode": "form",
            "requestId": "req-7",
            "requestedSchema": {"properties": {}}
        }));
        assert!(matches!(
            asked,
            Ok(CreateElicitationRequest {
                scope: ElicitationScope::Request(scope),
                ..
            }) if scope.request_id == RequestId::Str("req-7".to_owned())
        ));
    }

    #[test]
    fn a_text_field_with_constraints_the_app_does_not_use_still_reads_as_text() {
        let request: Result<CreateElicitationRequest, _> = serde_json::from_value(json!({
            "message": "Which one?",
            "mode": "form",
            "sessionId": "s",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "id": {"type": "string", "format": "uuid", "title": "Id"},
                    "code": {"type": "string", "pattern": 7, "minLength": 2}
                }
            }
        }));
        let Ok(request) = request else {
            unreachable!("the request reads: {request:?}");
        };
        let fields = request.requested_schema.properties.0;
        assert_eq!(fields.len(), 2);
        assert!(fields
            .iter()
            .all(|(_, field)| matches!(field, ElicitationPropertySchema::String(_))));
        assert!(matches!(
            &fields[1].1,
            ElicitationPropertySchema::String(text) if text.min_length == Some(2)
        ));
    }

    #[test]
    fn an_array_property_without_items_still_reads_as_an_array() {
        let request: Result<CreateElicitationRequest, _> = serde_json::from_value(json!({
            "message": "Pick",
            "mode": "form",
            "sessionId": "s",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "list": {"type": "array", "title": "List"},
                    "broken": {"type": "array", "items": null, "title": "Broken"}
                }
            }
        }));
        let Ok(request) = request else {
            unreachable!("the request reads: {request:?}");
        };
        assert!(matches!(
            request.requested_schema.properties.0[0].1,
            ElicitationPropertySchema::Array(_)
        ));
        assert!(matches!(
            request.requested_schema.properties.0[1].1,
            ElicitationPropertySchema::Array(_)
        ));
    }

    #[test]
    fn a_url_request_reads_its_id_and_url_without_printing_the_url() {
        let request: Result<CreateElicitationRequest, _> = serde_json::from_value(json!({
            "message": "Authorize access",
            "mode": "url",
            "requestId": "req-1",
            "elicitationId": "el-1",
            "url": "https://login.example.test/connect?token=secret-token"
        }));
        let Ok(request) = request else {
            unreachable!("the url request reads");
        };
        assert_eq!(request.mode, ElicitationMode::Url);
        assert_eq!(request.elicitation_id.as_deref(), Some("el-1"));
        assert_eq!(
            request.url.as_ref().map(AcpLinkUrl::as_str),
            Some("https://login.example.test/connect?token=secret-token")
        );
        assert!(matches!(request.scope, ElicitationScope::Request(_)));
        assert!(!format!("{request:?}").contains("secret-token"));
        let unknown: Result<CreateElicitationRequest, _> =
            serde_json::from_value(json!({"message": "Go", "mode": "teleport", "sessionId": "s"}));
        assert!(unknown.is_err());
        let missing: Result<CreateElicitationRequest, _> =
            serde_json::from_value(json!({"message": "Go", "mode": "url", "sessionId": "s"}));
        assert!(missing.is_err());
    }

    #[test]
    fn responses_and_value_types_write_the_spec_s_shapes() {
        let mut content = BTreeMap::new();
        content.insert(
            "name".to_owned(),
            ElicitationContentValue::String("Ada".to_owned()),
        );
        content.insert("count".to_owned(), ElicitationContentValue::Integer(2));
        content.insert("ratio".to_owned(), ElicitationContentValue::Number(0.5));
        content.insert("on".to_owned(), ElicitationContentValue::Boolean(true));
        content.insert(
            "tags".to_owned(),
            ElicitationContentValue::StringArray(vec!["a".to_owned(), "b".to_owned()]),
        );
        let accept = CreateElicitationResponse::new(ElicitationAction::Accept(
            ElicitationAcceptAction::new().content(content),
        ));
        assert_eq!(
            serde_json::to_value(accept).ok(),
            Some(json!({
                "action": "accept",
                "content": {
                    "count": 2,
                    "name": "Ada",
                    "on": true,
                    "ratio": 0.5,
                    "tags": ["a", "b"]
                }
            }))
        );
        assert_eq!(
            serde_json::to_value(CreateElicitationResponse::new(ElicitationAction::Decline)).ok(),
            Some(json!({"action": "decline"}))
        );
        assert_eq!(
            serde_json::to_value(CreateElicitationResponse::new(ElicitationAction::Cancel)).ok(),
            Some(json!({"action": "cancel"}))
        );
    }

    #[test]
    fn only_secure_or_loopback_http_links_without_credentials_are_kept() {
        assert!(link_target("https://login.example.test/connect?token=abc").is_some());
        for local in [
            "http://localhost:3000/callback",
            "http://127.0.0.1:3000/x",
            "http://[::1]:3000/x",
        ] {
            let target = link_target(local);
            assert!(target.is_some(), "{local}");
        }
        let target = link_target("https://xn--bcher-kva.example/x")
            .unwrap_or_else(|| unreachable!("a punycode host is kept"));
        assert_eq!(target.1, "xn--bcher-kva.example");
        for bad in [
            "http://example.test/x",
            "http://127.evil.com/x",
            "http://127.example.com:80/x",
            "http://localhost.evil.com/x",
            "https://user:secret@example.test/x",
            "https://user@example.test/x",
            "ftp://example.test/x",
            "javascript:alert(1)",
            "https://example.test/a b",
            "https://",
            "https:///x",
            "https://example..test/x",
            "https://example.test:notaport/x",
            "https://example.test:70000/x",
            "https://example.test:/x",
            "https://[::1/x",
            "https://[gg::1]/x",
            "https://example.test\\x",
            "https://example.test/\u{0007}",
            "https://example.test/\u{202e}x",
            "https://ex\u{00e4}mple.test/x",
        ] {
            assert!(link_target(bad).is_none(), "{bad}");
        }
        assert!(link_target("http://127.0.0.1:65535/x").is_some());
        assert!(link_target("http://127.0.0.1:65536/x").is_none());
    }
}
