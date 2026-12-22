use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use super::config::SessionConfigOption;
use super::ids::SessionId;
use super::lenient::readable_items;
use super::setup::SessionModeState;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSessionsRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub session_id: SessionId,
    pub cwd: PathBuf,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSessionsResponse {
    #[serde(default, deserialize_with = "readable_items")]
    pub sessions: Vec<SessionInfo>,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSessionRequest {
    pub session_id: SessionId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSessionTitleRequest {
    pub session_id: SessionId,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSessionTitleResponse {
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionOptionsRequest {
    pub cwd: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionOptionsResponse {
    #[serde(default)]
    pub modes: Option<SessionModeState>,
    #[serde(
        default,
        deserialize_with = "readable_items",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub config_options: Vec<SessionConfigOption>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn listing_and_title_wire_shapes_round_trip() {
        let listed: ListSessionsResponse = serde_json::from_value(json!({
            "sessions": [
                {"sessionId": "sess_1", "cwd": "/work", "title": "Fix", "updatedAt": "2025-10-29T14:22:15Z"},
                {"sessionId": "sess_2", "cwd": "/other"},
                {"bad": true}
            ],
            "nextCursor": "page-2"
        }))
        .unwrap_or_default();
        assert_eq!(listed.sessions.len(), 2);
        assert_eq!(listed.sessions[0].title.as_deref(), Some("Fix"));
        assert_eq!(
            listed.sessions[0].updated_at.as_deref(),
            Some("2025-10-29T14:22:15Z")
        );
        assert_eq!(listed.next_cursor.as_deref(), Some("page-2"));
        let request = ListSessionsRequest {
            cwd: Some(PathBuf::from("/work")),
            cursor: None,
        };
        assert_eq!(
            serde_json::to_value(&request).ok(),
            Some(json!({"cwd": "/work"}))
        );
        let title = SetSessionTitleRequest {
            session_id: SessionId("sess_1".to_owned()),
            title: "Rename".to_owned(),
        };
        assert_eq!(
            serde_json::to_value(&title).ok(),
            Some(json!({"sessionId": "sess_1", "title": "Rename"}))
        );
        let response: SetSessionTitleResponse = serde_json::from_value(json!({"title": "Rename"}))
            .unwrap_or_else(|error| unreachable!("the title reads: {error}"));
        assert_eq!(response.title, "Rename");
        let delete = DeleteSessionRequest {
            session_id: SessionId("sess_1".to_owned()),
        };
        assert_eq!(
            serde_json::to_value(&delete).ok(),
            Some(json!({"sessionId": "sess_1"}))
        );
    }

    #[test]
    fn session_options_read_modes_and_config_options_without_a_session_id_when_new() {
        let request = SessionOptionsRequest {
            cwd: PathBuf::from("/work"),
            session_id: None,
        };
        assert_eq!(
            serde_json::to_value(&request).ok(),
            Some(json!({"cwd": "/work"}))
        );
        let existing = SessionOptionsRequest {
            cwd: PathBuf::from("/work"),
            session_id: Some(SessionId("sess_1".to_owned())),
        };
        assert_eq!(
            serde_json::to_value(&existing).ok(),
            Some(json!({"cwd": "/work", "sessionId": "sess_1"}))
        );
        let response: SessionOptionsResponse = serde_json::from_value(json!({
            "modes": {"currentModeId": "ask", "availableModes": [{"id": "ask", "name": "Ask"}]},
            "configOptions": [
                {"id": "model", "name": "Model", "category": "model", "type": "select",
                 "currentValue": "one", "options": [{"value": "one", "name": "One"}]}
            ]
        }))
        .unwrap_or_default();
        assert_eq!(response.config_options.len(), 1);
        assert!(response.modes.is_some());
    }
}
