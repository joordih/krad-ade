use std::io::Read as _;

use super::request::{CliError, Listing, Options};
use super::verb::ApiAction;
use crate::protocol::{ApiCatalog, Callers, Request, RequestEntry, Stability};

const FROM_FILE: char = '@';
const FROM_STDIN: &str = "-";
const COLUMN: usize = 22;
const CALLERS_COLUMN: usize = 10;
const NAME_HEADER: &str = "REQUEST";
const CALLERS_HEADER: &str = "CALLERS";
const SUMMARY_HEADER: &str = "SUMMARY";
const DEPRECATED_MARK: &str = " (deprecated)";
const INTEGRATION_MARK: &str = " (integration)";
const ARGUMENTS: &str = "call arguments";

pub(super) fn api_request(options: &Options, action: ApiAction) -> Result<Request, CliError> {
    match action {
        ApiAction::Version | ApiAction::Info => Ok(Request::Hello),
        ApiAction::List => Ok(Request::Describe { name: None }),
        ApiAction::Describe => {
            let name = options.positional.get(1).ok_or(CliError::ApiNeedsAction)?;
            Ok(Request::Describe {
                name: Some(name.clone()),
            })
        }
        ApiAction::Call => {
            let name = options.positional.get(1).ok_or(CliError::ApiNeedsAction)?;
            let arguments = options
                .positional
                .get(2)
                .map(|given| arguments_text(given))
                .transpose()?;
            call_request(name, arguments.as_deref())
        }
    }
}

fn arguments_text(given: &str) -> Result<String, CliError> {
    let invalid = |error: &dyn std::fmt::Display| CliError::InvalidValue {
        what: ARGUMENTS.to_owned(),
        text: error.to_string(),
    };
    if given == FROM_STDIN {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| invalid(&error))?;
        return Ok(text);
    }
    match given.strip_prefix(FROM_FILE) {
        Some(file) => std::fs::read_to_string(file).map_err(|error| invalid(&error)),
        None => Ok(given.to_owned()),
    }
}

fn call_request(name: &str, arguments: Option<&str>) -> Result<Request, CliError> {
    let invalid = |error: serde_json::Error| CliError::InvalidValue {
        what: ARGUMENTS.to_owned(),
        text: error.to_string(),
    };
    let fields: Option<serde_json::Value> = arguments
        .map(serde_json::from_str)
        .transpose()
        .map_err(invalid)?;
    let bare = serde_json::Value::String(name.to_owned());
    let shaped = match fields {
        None => bare,
        Some(serde_json::Value::Object(fields)) if fields.is_empty() => {
            if let Ok(request) = serde_json::from_value(bare) {
                return Ok(request);
            }
            serde_json::json!({ name: fields })
        }
        Some(fields) => serde_json::json!({ name: fields }),
    };
    serde_json::from_value(shaped).map_err(invalid)
}

const fn callers_label(callers: Callers) -> &'static str {
    match callers {
        Callers::Everyone => "everyone",
        Callers::Terminals => "terminals",
        Callers::Leads => "leads",
        Callers::AppGit => "app git",
    }
}

const fn stability_mark(stability: Stability) -> &'static str {
    match stability {
        Stability::Stable => "",
        Stability::Integration => INTEGRATION_MARK,
        Stability::Deprecated => DEPRECATED_MARK,
    }
}

pub(super) fn render_catalog(request: &Request, catalog: &ApiCatalog, listing: Listing) -> String {
    let described = matches!(request, Request::Describe { name: Some(_) });
    if described {
        return catalog
            .requests
            .iter()
            .map(render_entry)
            .collect::<Vec<_>>()
            .join("\n\n");
    }
    if listing == Listing::Names {
        return catalog
            .requests
            .iter()
            .map(|entry| entry.name.clone())
            .collect::<Vec<_>>()
            .join("\n");
    }
    let header = format!("{NAME_HEADER:<COLUMN$}{CALLERS_HEADER:<CALLERS_COLUMN$}{SUMMARY_HEADER}");
    std::iter::once(header)
        .chain(catalog.requests.iter().map(|entry| {
            format!(
                "{:<COLUMN$}{:<CALLERS_COLUMN$}{}{}",
                entry.name,
                callers_label(entry.callers),
                entry.summary,
                stability_mark(entry.stability)
            )
        }))
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_entry(entry: &RequestEntry) -> String {
    let example = serde_json::to_string(&entry.example).unwrap_or_default();
    format!(
        "{}{}\n{}\nCallers: {}{}\nDeadline: {} s\nSince revision: {}\nExample: {example}",
        entry.name,
        stability_mark(entry.stability),
        entry.summary,
        callers_label(entry.callers),
        if entry.lead_only { ", leads only" } else { "" },
        entry.deadline_secs,
        entry.since.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_names_the_request_and_takes_its_fields_as_json() {
        assert_eq!(call_request("List", None), Ok(Request::List));
        assert_eq!(call_request("List", Some("{}")), Ok(Request::List));
        assert_eq!(
            call_request("Wait", Some(r#"{"target":4,"timeout_secs":60}"#)),
            Ok(Request::Wait {
                target: 4,
                timeout_secs: 60
            })
        );
        assert!(matches!(
            call_request("Wait", Some("{not json")),
            Err(CliError::InvalidValue { .. })
        ));
        assert!(matches!(
            call_request("Nothing", None),
            Err(CliError::InvalidValue { .. })
        ));
    }

    #[test]
    fn the_listing_shows_callers_and_marks_what_is_not_stable() {
        let catalog = crate::protocol::api_catalog(None);
        let listed = render_catalog(&Request::Describe { name: None }, &catalog, Listing::Full);
        assert!(listed.starts_with(NAME_HEADER));
        assert!(listed.contains("Check"));
        assert!(listed.contains(DEPRECATED_MARK));
        let quiet = render_catalog(&Request::Describe { name: None }, &catalog, Listing::Names);
        assert!(quiet.lines().all(|line| !line.contains(' ')));
        let one = crate::protocol::api_catalog(Some("Spawn"));
        let described = render_catalog(
            &Request::Describe {
                name: Some("Spawn".to_owned()),
            },
            &one,
            Listing::Full,
        );
        assert!(described.contains("leads only"));
        assert!(described.contains(r#"Example: {"Spawn":"#));
    }
}
