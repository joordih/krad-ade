#[cfg(test)]
use agent_client_protocol_schema::v1::SessionUpdate;
use agent_client_protocol_schema::v1::{SessionModeState, SessionNotification};
use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use tracing::debug;

const AVAILABLE_MODES: &str = "availableModes";

pub(super) fn readable_items<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let items = Option::<Vec<Value>>::deserialize(deserializer)?;
    Ok(items.map_or_default(keep_readable))
}

pub(super) fn readable_modes<'de, D>(deserializer: D) -> Result<Option<SessionModeState>, D::Error>
where
    D: Deserializer<'de>,
{
    let Some(mut modes) = Option::<Map<String, Value>>::deserialize(deserializer)? else {
        return Ok(None);
    };
    modes
        .entry(AVAILABLE_MODES)
        .or_insert_with(|| Value::Array(Vec::new()));
    serde_json::from_value(Value::Object(modes))
        .map(Some)
        .map_err(D::Error::custom)
}

pub(super) fn offered<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    let offer = Value::deserialize(deserializer)?;
    Ok(!matches!(offer, Value::Null | Value::Bool(false)))
}

pub(super) fn keep_readable<T: DeserializeOwned>(items: Vec<Value>) -> Vec<T> {
    items
        .into_iter()
        .filter_map(|item| {
            serde_json::from_value(item)
                .inspect_err(|error| debug!(category = ?error.classify(), "skipped an ACP item the app cannot read"))
                .ok()
        })
        .collect()
}

pub(super) fn read_notification(
    mut params: Value,
) -> Result<SessionNotification, serde_json::Error> {
    if let Some(update) = params.get_mut("update") {
        normalize_update(update);
    }
    serde_json::from_value(params)
}

pub(super) fn clean_config_options(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("select") {
                match map.get_mut("options") {
                    None | Some(Value::Null) => {
                        map.insert("options".to_owned(), Value::Array(Vec::new()));
                    }
                    Some(Value::Array(options)) => {
                        let mut cleaned = Vec::new();
                        for mut entry in std::mem::take(options) {
                            if is_config_group(&entry) {
                                if let Some(Value::Array(group_options)) = entry.get_mut("options")
                                {
                                    for option in group_options.iter() {
                                        if is_config_choice(option) {
                                            cleaned.push(option.clone());
                                        }
                                    }
                                }
                            } else if is_config_choice(&entry) {
                                clean_config_options(&mut entry);
                                cleaned.push(entry);
                            }
                        }
                        *options = cleaned;
                    }
                    Some(_) => {}
                }
            }
            for child in map.values_mut() {
                clean_config_options(child);
            }
        }
        Value::Array(items) => {
            for item in items {
                clean_config_options(item);
            }
        }
        _ => {}
    }
}

fn is_config_group(value: &Value) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    map.get("group").and_then(Value::as_str).is_some()
        && map.get("name").and_then(Value::as_str).is_some()
        && map.get("options").is_some_and(Value::is_array)
}

fn is_config_choice(value: &Value) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    map.get("value").and_then(Value::as_str).is_some()
        && map.get("name").and_then(Value::as_str).is_some()
}

#[cfg(test)]
pub(super) fn read_update(mut value: Value) -> Result<SessionUpdate, serde_json::Error> {
    normalize_update(&mut value);
    serde_json::from_value(value)
}

fn normalize_update(update: &mut Value) {
    let kind = update
        .get("sessionUpdate")
        .and_then(Value::as_str)
        .map(str::to_owned);
    match kind.as_deref() {
        Some("plan") => {
            if let Some(entries) = update.get_mut("entries") {
                normalize_plan_entries(entries);
            }
        }
        Some("plan_update") => {
            if let Some(entries) = update
                .get_mut("plan")
                .and_then(|plan| plan.get_mut("entries"))
            {
                normalize_plan_entries(entries);
            }
        }
        Some("config_option_update") => clean_config_options(update),
        Some("subagent_update") => {
            if let Some(capabilities) = update.get_mut("capabilities") {
                normalize_subagent_capabilities(capabilities);
            }
        }
        _ => {}
    }
}

fn normalize_subagent_capabilities(capabilities: &mut Value) {
    let Value::Object(capabilities) = capabilities else {
        return;
    };
    let Some(cancel) = capabilities.get("cancel") else {
        return;
    };
    let replacement = match cancel {
        Value::Null | Value::Object(_) => None,
        Value::Bool(false) => Some(Value::Null),
        _ => Some(Value::Object(serde_json::Map::new())),
    };
    if let Some(replacement) = replacement {
        capabilities.insert("cancel".to_owned(), replacement);
    }
}

fn normalize_plan_entries(entries: &mut Value) {
    let Value::Array(entries) = entries else {
        return;
    };
    for entry in entries {
        let Some(entry) = entry.as_object_mut() else {
            continue;
        };
        if let Some(priority) = entry.get("priority") {
            if !matches!(priority.as_str(), Some("high" | "medium" | "low")) {
                entry.insert("priority".to_owned(), Value::String("medium".to_owned()));
            }
        }
        if let Some(status) = entry.get("status") {
            if !matches!(
                status.as_str(),
                Some("pending" | "in_progress" | "completed")
            ) {
                entry.insert("status".to_owned(), Value::String("pending".to_owned()));
            }
        }
    }
}

#[cfg(test)]
mod tests;
