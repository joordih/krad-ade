use serde::{Deserialize, Serialize};
use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

const POSITION_MARK: char = '@';
const HANDLE_SEPARATOR: char = ':';

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    Terminal,
    Session,
    Group,
    Kraddie,
    Automation,
    Environment,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum TargetId {
    Number(u64),
    Name(String),
}

impl fmt::Display for TargetId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => write!(formatter, "{number}"),
            Self::Name(name) => formatter.write_str(name),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TargetCandidate {
    pub kind: TargetKind,
    pub id: TargetId,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TargetQuery {
    Id(u64),
    Handle { environment: String, terminal: u64 },
    Position(NonZeroU32),
    Label(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EmptyTargetQuery;

impl fmt::Display for EmptyTargetQuery {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an empty target")
    }
}

impl std::error::Error for EmptyTargetQuery {}

impl FromStr for TargetQuery {
    type Err = EmptyTargetQuery;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        if text.is_empty() {
            return Err(EmptyTargetQuery);
        }
        if let Ok(id) = text.parse::<u64>() {
            return Ok(Self::Id(id));
        }
        if let Some(position) = text
            .strip_prefix(POSITION_MARK)
            .and_then(|position| position.parse::<NonZeroU32>().ok())
        {
            return Ok(Self::Position(position));
        }
        if let Some((environment, terminal)) = text
            .rsplit_once(HANDLE_SEPARATOR)
            .and_then(|(environment, terminal)| Some((environment, terminal.parse::<u64>().ok()?)))
            .filter(|(environment, _)| !environment.is_empty())
        {
            return Ok(Self::Handle {
                environment: environment.to_owned(),
                terminal,
            });
        }
        Ok(Self::Label(text.to_owned()))
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Resolution {
    Resolved {
        target: TargetCandidate,
    },
    NotFound,
    Ambiguous {
        candidates: Vec<TargetCandidate>,
    },
    #[serde(other)]
    Unknown,
}

impl TargetCandidate {
    fn has_id(&self, id: u64) -> bool {
        self.id == TargetId::Number(id)
    }

    fn is_called(&self, label: &str) -> bool {
        self.label.eq_ignore_ascii_case(label)
            || matches!(&self.id, TargetId::Name(name) if name.eq_ignore_ascii_case(label))
    }
}

fn settled(found: Vec<&TargetCandidate>) -> Option<Resolution> {
    match found.as_slice() {
        [] => None,
        [only] => Some(Resolution::Resolved {
            target: (*only).clone(),
        }),
        _ => Some(Resolution::Ambiguous {
            candidates: found.into_iter().cloned().collect(),
        }),
    }
}

#[must_use]
pub fn resolve_target(candidates: &[TargetCandidate], query: &TargetQuery) -> Resolution {
    let matching = |test: &dyn Fn(&TargetCandidate) -> bool| {
        settled(
            candidates
                .iter()
                .filter(|candidate| test(candidate))
                .collect(),
        )
    };
    let found = match query {
        TargetQuery::Id(id) => matching(&|candidate| candidate.has_id(*id))
            .or_else(|| matching(&|candidate| candidate.is_called(&id.to_string()))),
        TargetQuery::Handle {
            environment,
            terminal,
        } => matching(&|candidate| {
            candidate.kind == TargetKind::Terminal
                && candidate.has_id(*terminal)
                && candidate.environment.as_deref() == Some(environment.as_str())
        }),
        TargetQuery::Position(position) => {
            matching(&|candidate| candidate.position == Some(position.get()))
        }
        TargetQuery::Label(label) => matching(&|candidate| candidate.is_called(label)),
    };
    found.unwrap_or(Resolution::NotFound)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum CompletionForm {
    Label,
    Position,
    Id,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct TargetCompletion {
    pub value: String,
    pub form: CompletionForm,
    pub target: TargetCandidate,
}

fn starts_with_folded(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

#[must_use]
pub fn complete_target(candidates: &[TargetCandidate], prefix: &str) -> Vec<TargetCompletion> {
    let completion = |value: String, form, target: &TargetCandidate| TargetCompletion {
        value,
        form,
        target: target.clone(),
    };
    let mut labels: Vec<TargetCompletion> = candidates
        .iter()
        .filter(|candidate| starts_with_folded(&candidate.label, prefix))
        .map(|candidate| completion(candidate.label.clone(), CompletionForm::Label, candidate))
        .collect();
    labels.sort_by_key(|completion| completion.value.to_lowercase());
    let positional = prefix.strip_prefix(POSITION_MARK).unwrap_or(prefix);
    let positions = candidates.iter().filter_map(|candidate| {
        let position = candidate.position?.to_string();
        position.starts_with(positional).then(|| {
            completion(
                format!("{POSITION_MARK}{position}"),
                CompletionForm::Position,
                candidate,
            )
        })
    });
    let ids = candidates
        .iter()
        .filter(|candidate| candidate.id.to_string().starts_with(prefix))
        .map(|candidate| completion(candidate.id.to_string(), CompletionForm::Id, candidate));
    labels.into_iter().chain(positions).chain(ids).collect()
}

#[cfg(test)]
mod tests;
