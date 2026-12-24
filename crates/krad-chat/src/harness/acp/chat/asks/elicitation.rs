mod answer;

use std::collections::{BTreeMap, HashSet};

use self::answer::{Choice, Field, FieldKind, NO_LABEL, YES_LABEL};

use agent_client_protocol_schema::v1::{
    CreateElicitationResponse, ElicitationPropertySchema, EnumOption, IntegerPropertySchema,
    MultiSelectItems, MultiSelectPropertySchema, NumberPropertySchema, StringPropertySchema,
};

use crate::harness::acp::elicitation::{accepted, cancelled, declined, CreateElicitationRequest};
use crate::live::control::{AskAnswer, PickedAnswer, Question, QuestionOption};

const LEAVE_EMPTY_LABEL: &str = "(Leave this field empty)";
const HIDDEN_OTHER: &str = "Other";
const DEFAULT_QUESTION: &str = "Value";
const OPTION_FALLBACK: &str = "Option";
const HIDDEN_SUFFIX: &str = " value";
const COUNT_START: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InvalidAnswer {
    pub(crate) question: usize,
    pub(crate) reason: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Form {
    pub(crate) questions: Vec<Question>,
    fields: Vec<Field>,
}

fn metadata(property: &ElicitationPropertySchema) -> (Option<&str>, Option<&str>) {
    match property {
        ElicitationPropertySchema::String(property) => {
            (property.title.as_deref(), property.description.as_deref())
        }
        ElicitationPropertySchema::Number(property) => {
            (property.title.as_deref(), property.description.as_deref())
        }
        ElicitationPropertySchema::Integer(property) => {
            (property.title.as_deref(), property.description.as_deref())
        }
        ElicitationPropertySchema::Boolean(property) => {
            (property.title.as_deref(), property.description.as_deref())
        }
        ElicitationPropertySchema::Array(property) => {
            (property.title.as_deref(), property.description.as_deref())
        }
        _ => (None, None),
    }
}

fn non_empty(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.trim().is_empty())
}

fn is_hidden_label(label: &str) -> bool {
    let trimmed = label.trim();
    trimmed.is_empty()
        || trimmed
            .trim_end_matches(['.', '…'])
            .eq_ignore_ascii_case(HIDDEN_OTHER)
}

fn base_label(label: &str, fallback: &str) -> String {
    if !is_hidden_label(label) {
        return label.to_owned();
    }
    if !is_hidden_label(fallback) {
        return fallback.to_owned();
    }
    let fallback = fallback.trim();
    if !fallback.is_empty() {
        return format!("{fallback}{HIDDEN_SUFFIX}");
    }
    let label = label.trim();
    if !label.is_empty() {
        return format!("{label}{HIDDEN_SUFFIX}");
    }
    OPTION_FALLBACK.to_owned()
}

fn unique_label(label: String, used: &mut HashSet<String>) -> String {
    if used.insert(label.clone()) {
        return label;
    }
    let mut count = COUNT_START;
    loop {
        let candidate = format!("{label} ({count})");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        count += 1;
    }
}

fn unique_text(base: &str, disambiguator: &str, used: &mut HashSet<String>) -> String {
    if used.insert(base.to_owned()) {
        return base.to_owned();
    }
    let mut count = COUNT_START;
    loop {
        let candidate = if count == COUNT_START {
            format!("{base} ({disambiguator})")
        } else {
            format!("{base} ({disambiguator} {count})")
        };
        if used.insert(candidate.clone()) {
            return candidate;
        }
        count += 1;
    }
}

fn question_text(
    title: Option<&str>,
    description: Option<&str>,
    key: &str,
    used: &mut HashSet<String>,
) -> String {
    let base = non_empty(title)
        .or_else(|| non_empty(description))
        .unwrap_or(key);
    let base = if base.trim().is_empty() {
        DEFAULT_QUESTION
    } else {
        base
    };
    unique_text(base, key, used)
}

fn from_enum_options(options: Vec<EnumOption>, used: &mut HashSet<String>) -> Vec<Choice> {
    options
        .into_iter()
        .map(|option| Choice {
            label: unique_label(base_label(&option.title, &option.value), used),
            value: option.value,
            description: option.description,
        })
        .collect()
}

fn from_values(values: Vec<String>, used: &mut HashSet<String>) -> Vec<Choice> {
    values
        .into_iter()
        .map(|value| {
            let label = unique_label(base_label(&value, &value), used);
            Choice {
                label,
                value,
                description: None,
            }
        })
        .collect()
}

fn string_kind(property: &StringPropertySchema, used: &mut HashSet<String>) -> Option<FieldKind> {
    let titled = property.one_of.as_ref();
    let plain = property.enum_values.as_ref();
    let choices = match (titled, plain) {
        (Some(options), _) if !options.is_empty() => Some(from_enum_options(options.clone(), used)),
        (_, Some(values)) if !values.is_empty() => Some(from_values(values.clone(), used)),
        (Some(_), _) | (_, Some(_)) => return None,
        (None, None) => None,
    };
    Some(match choices {
        Some(choices) => FieldKind::Choice {
            choices,
            multi: false,
            min_items: None,
            max_items: None,
            min_length: property.min_length,
            max_length: property.max_length,
        },
        None => FieldKind::Text {
            min_length: property.min_length,
            max_length: property.max_length,
        },
    })
}

fn array_choices(
    property: &MultiSelectPropertySchema,
    used: &mut HashSet<String>,
) -> Option<Vec<Choice>> {
    match &property.items {
        MultiSelectItems::String(values) if !values.values.is_empty() => {
            Some(from_values(values.values.clone(), used))
        }
        MultiSelectItems::Titled(options) if !options.options.is_empty() => {
            Some(from_enum_options(options.options.clone(), used))
        }
        _ => None,
    }
}

fn number_kind(property: &NumberPropertySchema) -> FieldKind {
    FieldKind::Number {
        minimum: property.minimum,
        maximum: property.maximum,
    }
}

fn integer_kind(property: &IntegerPropertySchema) -> FieldKind {
    FieldKind::Integer {
        minimum: property.minimum,
        maximum: property.maximum,
    }
}

fn build_kind(
    property: &ElicitationPropertySchema,
    used_options: &mut HashSet<String>,
) -> Option<FieldKind> {
    match property {
        ElicitationPropertySchema::String(property) => string_kind(property, used_options),
        ElicitationPropertySchema::Number(property) => Some(number_kind(property)),
        ElicitationPropertySchema::Integer(property) => Some(integer_kind(property)),
        ElicitationPropertySchema::Boolean(_) => Some(FieldKind::Boolean),
        ElicitationPropertySchema::Array(property) => {
            let choices = array_choices(property, used_options)?;
            Some(FieldKind::Choice {
                choices,
                multi: true,
                min_items: property.min_items,
                max_items: property.max_items,
                min_length: None,
                max_length: None,
            })
        }
        _ => None,
    }
}

fn question_options(field: &Field) -> Vec<QuestionOption> {
    let mut options: Vec<QuestionOption> = match &field.kind {
        FieldKind::Boolean => vec![
            QuestionOption {
                label: YES_LABEL.to_owned(),
                description: None,
            },
            QuestionOption {
                label: NO_LABEL.to_owned(),
                description: None,
            },
        ],
        FieldKind::Choice { choices, .. } => choices
            .iter()
            .map(|choice| QuestionOption {
                label: choice.label.clone(),
                description: choice.description.clone(),
            })
            .collect(),
        FieldKind::Text { .. } | FieldKind::Integer { .. } | FieldKind::Number { .. } => Vec::new(),
    };
    if let Some(leave_empty) = &field.leave_empty {
        options.push(QuestionOption {
            label: leave_empty.clone(),
            description: None,
        });
    }
    options
}

impl Form {
    pub(crate) fn attributed(mut self, label: &str) -> Self {
        if let Some(first) = self.questions.first_mut() {
            let header = first
                .header
                .as_deref()
                .map(str::trim)
                .filter(|header| !header.is_empty());
            first.header = Some(match header {
                Some(header) => format!("{label}: {header}"),
                None => label.to_owned(),
            });
        }
        self
    }

    pub(crate) fn from_request(request: &CreateElicitationRequest) -> Option<Self> {
        if request.requested_schema.properties.0.is_empty() {
            return None;
        }
        let required: HashSet<&str> = request
            .requested_schema
            .required
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(String::as_str)
            .collect();
        let mut fields = Vec::new();
        let mut questions = Vec::new();
        let mut used_questions = HashSet::new();
        let mut message_left = non_empty(Some(request.message.as_str())).map(str::to_owned);
        for (key, property) in &request.requested_schema.properties.0 {
            let is_required = required.contains(key.as_str());
            let mut used_options = HashSet::new();
            let Some(kind) = build_kind(property, &mut used_options) else {
                if is_required {
                    return None;
                }
                continue;
            };
            let (title, description) = metadata(property);
            let text = question_text(title, description, key, &mut used_questions);
            let leave_empty = if is_required {
                None
            } else {
                let label = unique_label(LEAVE_EMPTY_LABEL.to_owned(), &mut used_options);
                Some(label)
            };
            let field = Field {
                key: key.clone(),
                question: text.clone(),
                required: is_required,
                kind,
                leave_empty,
            };
            let header = message_left.take();
            let multi_select = matches!(field.kind, FieldKind::Choice { multi: true, .. });
            let options = question_options(&field);
            questions.push(Question {
                text,
                header,
                options,
                multi_select,
            });
            fields.push(field);
        }
        if fields.is_empty() {
            return None;
        }
        if required
            .iter()
            .any(|name| !fields.iter().any(|field| field.key == *name))
        {
            return None;
        }
        Some(Self { questions, fields })
    }

    pub(crate) fn answer(
        &self,
        answer: &AskAnswer,
    ) -> Result<CreateElicitationResponse, InvalidAnswer> {
        match answer {
            AskAnswer::Deny { .. } => Ok(declined()),
            AskAnswer::Answers(answers) => self.accept(answers),
            AskAnswer::Allow
            | AskAnswer::AllowAlways
            | AskAnswer::ApprovePlan { .. }
            | AskAnswer::Chosen(_) => Ok(cancelled()),
        }
    }

    fn accept(&self, answers: &[PickedAnswer]) -> Result<CreateElicitationResponse, InvalidAnswer> {
        let mut picked: Vec<Option<&PickedAnswer>> = vec![None; self.fields.len()];
        for answer in answers {
            let Some(index) = self
                .fields
                .iter()
                .position(|field| field.question == answer.question)
            else {
                return Err(InvalidAnswer {
                    question: 0,
                    reason: format!("Unknown question: {}", answer.question),
                });
            };
            if picked[index].is_some() {
                return Err(InvalidAnswer {
                    question: index,
                    reason: format!("Answered twice: {}", answer.question),
                });
            }
            picked[index] = Some(answer);
        }
        let mut content = BTreeMap::new();
        for (index, field) in self.fields.iter().enumerate() {
            let Some(answer) = picked[index] else {
                return Err(InvalidAnswer {
                    question: index,
                    reason: format!("Missing answer for {}", field.question),
                });
            };
            if let Some(value) = field.value(answer).map_err(|reason| InvalidAnswer {
                question: index,
                reason,
            })? {
                content.insert(field.key.clone(), value);
            }
        }
        Ok(accepted(content))
    }

    pub(crate) fn reasked(&self, error: &InvalidAnswer) -> Vec<Question> {
        let mut questions = self.questions.clone();
        let message = questions
            .first()
            .and_then(|question| question.header.as_deref())
            .filter(|header| !header.trim().is_empty())
            .map(str::to_owned);
        if let Some(question) = questions.get_mut(error.question) {
            let header = if error.question == 0 {
                message.map_or_else(
                    || error.reason.clone(),
                    |message| format!("{message}\n{}", error.reason),
                )
            } else {
                error.reason.clone()
            };
            question.header = Some(header);
        }
        questions
    }
}

#[cfg(test)]
mod tests;
