use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;

use super::ids::{SessionId, ToolCallId};
use super::rpc::RequestId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElicitationMode {
    Form,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElicitationSessionScope {
    pub session_id: SessionId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<ToolCallId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElicitationRequestScope {
    pub request_id: RequestId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ElicitationScope {
    Session(ElicitationSessionScope),
    Request(ElicitationRequestScope),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElicitationSchemaType {
    #[default]
    Object,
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
pub struct ElicitationProperties(pub Vec<(String, ElicitationProperty)>);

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
                while let Some((name, property)) =
                    map.next_entry::<String, ElicitationProperty>()?
                {
                    properties.push((name, property));
                }
                Ok(ElicitationProperties(properties))
            }
        }
        deserializer.deserialize_map(PropertiesVisitor)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ElicitationProperty {
    String(StringProperty),
    Number(NumberProperty),
    Integer(IntegerProperty),
    Boolean(BooleanProperty),
    Array(ArrayProperty),
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StringProperty {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub min_length: Option<u32>,
    #[serde(default)]
    pub max_length: Option<u32>,
    #[serde(rename = "enum", default)]
    pub values: Option<Vec<String>>,
    #[serde(default)]
    pub one_of: Option<Vec<EnumOption>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NumberProperty {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub minimum: Option<f64>,
    #[serde(default)]
    pub maximum: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegerProperty {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub minimum: Option<i64>,
    #[serde(default)]
    pub maximum: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BooleanProperty {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrayProperty {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub min_items: Option<u64>,
    #[serde(default)]
    pub max_items: Option<u64>,
    #[serde(default)]
    pub items: Option<MultiSelectItems>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct EnumOption {
    #[serde(rename = "const")]
    pub value: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MultiSelectItems {
    Plain(Vec<String>),
    Titled(Vec<EnumOption>),
    Unknown,
}

impl<'de> Deserialize<'de> for MultiSelectItems {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        let Value::Object(map) = &value else {
            return Ok(Self::Unknown);
        };
        let kind = map.get("type").and_then(Value::as_str);
        if kind == Some("string") {
            let values = map
                .get("enum")
                .and_then(Value::as_array)
                .and_then(|values| {
                    values
                        .iter()
                        .map(|value| value.as_str().map(str::to_owned))
                        .collect::<Option<Vec<_>>>()
                });
            return Ok(values.map_or(Self::Unknown, Self::Plain));
        }
        if kind.is_none() {
            if let Some(any_of) = map.get("anyOf") {
                let options = serde_json::from_value::<Vec<EnumOption>>(any_of.clone())
                    .map_err(serde::de::Error::custom)?;
                return Ok(Self::Titled(options));
            }
        }
        Ok(Self::Unknown)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateElicitationRequest {
    pub message: String,
    pub mode: ElicitationMode,
    pub requested_schema: ElicitationSchema,
    #[serde(flatten)]
    pub scope: ElicitationScope,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ElicitationContentValue {
    String(String),
    Integer(i64),
    Number(f64),
    Boolean(bool),
    StringArray(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum CreateElicitationResponse {
    Accept {
        content: BTreeMap<String, ElicitationContentValue>,
    },
    Decline,
    Cancel,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        assert_eq!(
            request.scope,
            ElicitationScope::Session(ElicitationSessionScope {
                session_id: SessionId("sess_1".to_owned()),
                tool_call_id: Some(ToolCallId("call_1".to_owned())),
            })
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
            ElicitationProperty::Unknown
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
                scope: ElicitationScope::Request(ElicitationRequestScope {
                    request_id: RequestId::Text(ref id)
                }),
                ..
            }) if id == "req-7"
        ));
    }

    #[test]
    fn a_url_or_unknown_mode_does_not_read_as_a_form() {
        for mode in ["url", "teleport"] {
            let request: Result<CreateElicitationRequest, _> =
                serde_json::from_value(json!({"message": "Go", "mode": mode, "sessionId": "s"}));
            assert!(request.is_err());
        }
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
        assert_eq!(
            serde_json::to_value(CreateElicitationResponse::Accept { content }).ok(),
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
            serde_json::to_value(CreateElicitationResponse::Decline).ok(),
            Some(json!({"action": "decline"}))
        );
        assert_eq!(
            serde_json::to_value(CreateElicitationResponse::Cancel).ok(),
            Some(json!({"action": "cancel"}))
        );
    }
}
