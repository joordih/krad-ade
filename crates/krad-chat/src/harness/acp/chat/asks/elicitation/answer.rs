use std::collections::HashSet;

use crate::live::control::PickedAnswer;
use agent_client_protocol_schema::v1::ElicitationContentValue;

pub(super) const YES_LABEL: &str = "Yes";
pub(super) const NO_LABEL: &str = "No";
const TRUE_LABEL: &str = "true";
const FALSE_LABEL: &str = "false";

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Field {
    pub(super) key: String,
    pub(super) question: String,
    pub(super) required: bool,
    pub(super) kind: FieldKind,
    pub(super) leave_empty: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum FieldKind {
    Text {
        min_length: Option<u32>,
        max_length: Option<u32>,
    },
    Integer {
        minimum: Option<i64>,
        maximum: Option<i64>,
    },
    Number {
        minimum: Option<f64>,
        maximum: Option<f64>,
    },
    Boolean,
    Choice {
        choices: Vec<Choice>,
        multi: bool,
        min_items: Option<u64>,
        max_items: Option<u64>,
        min_length: Option<u32>,
        max_length: Option<u32>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Choice {
    pub(super) label: String,
    pub(super) value: String,
    pub(super) description: Option<String>,
}

impl Field {
    pub(super) fn value(
        &self,
        answer: &PickedAnswer,
    ) -> Result<Option<ElicitationContentValue>, String> {
        let labels = &answer.labels;
        if labels.is_empty() {
            return Err(format!(
                "Answer every question to continue: {}",
                self.question
            ));
        }
        if self.leaves_empty(labels)? {
            return Ok(None);
        }
        let mut seen = HashSet::new();
        for label in labels {
            if !seen.insert(label.as_str()) {
                return Err(format!("Choose each option once for {}", self.question));
            }
        }
        let value = match &self.kind {
            FieldKind::Boolean => self.boolean_value(labels)?,
            FieldKind::Text {
                min_length,
                max_length,
            } => self.text_value(labels, *min_length, *max_length)?,
            FieldKind::Integer { minimum, maximum } => {
                self.integer_value(labels, *minimum, *maximum)?
            }
            FieldKind::Number { minimum, maximum } => {
                self.number_value(labels, *minimum, *maximum)?
            }
            FieldKind::Choice { .. } => self.choice_answer(labels, &self.kind)?,
        };
        Ok(Some(value))
    }

    fn leaves_empty(&self, labels: &[String]) -> Result<bool, String> {
        let Some(leave_empty) = &self.leave_empty else {
            return Ok(false);
        };
        if !labels.iter().any(|label| label == leave_empty) {
            return Ok(false);
        }
        if labels.len() > 1 {
            return Err(format!(
                "Choose either {leave_empty} or a value for {}",
                self.question
            ));
        }
        if self.required {
            return Err(format!("{} is required", self.question));
        }
        Ok(true)
    }

    fn boolean_value(&self, labels: &[String]) -> Result<ElicitationContentValue, String> {
        let text = single_label(labels, self)?;
        let value = parse_bool(text.trim())
            .ok_or_else(|| format!("Choose Yes or No for {}", self.question))?;
        Ok(ElicitationContentValue::Boolean(value))
    }

    fn text_value(
        &self,
        labels: &[String],
        min_length: Option<u32>,
        max_length: Option<u32>,
    ) -> Result<ElicitationContentValue, String> {
        let value = single_label(labels, self)?.to_owned();
        self.check_length(&value, min_length, max_length)?;
        Ok(ElicitationContentValue::String(value))
    }

    fn check_length(
        &self,
        value: &str,
        min_length: Option<u32>,
        max_length: Option<u32>,
    ) -> Result<(), String> {
        let length = u32::try_from(value.chars().count()).unwrap_or(u32::MAX);
        if min_length.is_some_and(|min| length < min) {
            return Err(format!("{} is too short", self.question));
        }
        if max_length.is_some_and(|max| length > max) {
            return Err(format!("{} is too long", self.question));
        }
        Ok(())
    }

    fn integer_value(
        &self,
        labels: &[String],
        minimum: Option<i64>,
        maximum: Option<i64>,
    ) -> Result<ElicitationContentValue, String> {
        let value = single_number(labels, self)?;
        if minimum.is_some_and(|min| value < min) {
            return Err(format!("{} is below its minimum", self.question));
        }
        if maximum.is_some_and(|max| value > max) {
            return Err(format!("{} is above its maximum", self.question));
        }
        Ok(ElicitationContentValue::Integer(value))
    }

    fn number_value(
        &self,
        labels: &[String],
        minimum: Option<f64>,
        maximum: Option<f64>,
    ) -> Result<ElicitationContentValue, String> {
        let text = single_label(labels, self)?;
        let value = text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("{} must be a number", self.question))?;
        if minimum.is_some_and(|min| value < min) {
            return Err(format!("{} is below its minimum", self.question));
        }
        if maximum.is_some_and(|max| value > max) {
            return Err(format!("{} is above its maximum", self.question));
        }
        Ok(ElicitationContentValue::Number(value))
    }

    fn choice_answer(
        &self,
        labels: &[String],
        kind: &FieldKind,
    ) -> Result<ElicitationContentValue, String> {
        let FieldKind::Choice {
            choices,
            multi,
            min_items,
            max_items,
            min_length,
            max_length,
        } = kind
        else {
            return Err(format!("{} is not a choice", self.question));
        };
        if !multi {
            let text = single_label(labels, self)?;
            let value = choice_value(choices, text)
                .map_err(|()| format!("Choose an offered value for {}", self.question))?;
            self.check_length(&value, *min_length, *max_length)?;
            return Ok(ElicitationContentValue::String(value));
        }
        let values: Vec<String> = labels
            .iter()
            .map(|label| choice_value(choices, label))
            .collect::<Result<_, _>>()
            .map_err(|()| format!("Choose an offered value for {}", self.question))?;
        for value in &values {
            self.check_length(value, *min_length, *max_length)?;
        }
        let count = u64::try_from(values.len()).unwrap_or(u64::MAX);
        if min_items.is_some_and(|min| count < min) {
            return Err(format!("Choose more values for {}", self.question));
        }
        if max_items.is_some_and(|max| count > max) {
            return Err(format!("Choose fewer values for {}", self.question));
        }
        Ok(ElicitationContentValue::StringArray(values))
    }
}

fn single_label<'a>(labels: &'a [String], field: &Field) -> Result<&'a str, String> {
    if labels.len() != 1 {
        return Err(format!("Choose one answer for {}", field.question));
    }
    Ok(labels[0].as_str())
}

fn single_number(labels: &[String], field: &Field) -> Result<i64, String> {
    single_label(labels, field)?
        .trim()
        .parse::<i64>()
        .map_err(|_| format!("{} must be a whole number", field.question))
}

fn parse_bool(text: &str) -> Option<bool> {
    if text.eq_ignore_ascii_case(YES_LABEL) || text.eq_ignore_ascii_case(TRUE_LABEL) {
        Some(true)
    } else if text.eq_ignore_ascii_case(NO_LABEL) || text.eq_ignore_ascii_case(FALSE_LABEL) {
        Some(false)
    } else {
        None
    }
}

fn choice_value(choices: &[Choice], label: &str) -> Result<String, ()> {
    choices
        .iter()
        .find(|choice| choice.label == label)
        .or_else(|| choices.iter().find(|choice| choice.value == label))
        .map(|choice| choice.value.clone())
        .ok_or(())
}
