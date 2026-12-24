use super::*;
use agent_client_protocol_schema::v1::{
    CreateElicitationResponse, ElicitationAction, ElicitationContentValue,
};

use crate::harness::acp::elicitation::CreateElicitationRequest;
use crate::live::control::PickedAnswer;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn request(properties: &Value, required: &[&str]) -> CreateElicitationRequest {
    serde_json::from_value(json!({
        "message": "Please fill this in",
        "mode": "form",
        "sessionId": "sess_1",
        "requestedSchema": {
            "type": "object",
            "properties": properties,
            "required": required
        }
    }))
    .unwrap_or_else(|error| unreachable!("a valid form request: {error}"))
}

fn picked(answers: &[(&str, &[&str])]) -> AskAnswer {
    AskAnswer::Answers(
        answers
            .iter()
            .map(|(question, labels)| PickedAnswer {
                question: (*question).to_owned(),
                labels: labels.iter().map(|label| (*label).to_owned()).collect(),
            })
            .collect(),
    )
}

fn content(
    form: &Form,
    answer: &AskAnswer,
) -> Result<BTreeMap<String, ElicitationContentValue>, InvalidAnswer> {
    match form.answer(answer)? {
        CreateElicitationResponse {
            action: ElicitationAction::Accept(action),
            ..
        } => Ok(action.content.unwrap_or_default()),
        other => Err(InvalidAnswer {
            question: 0,
            reason: format!("unexpected response: {other:?}"),
        }),
    }
}

fn property_values() -> Value {
    json!({
        "name": {"type": "string", "title": "Name", "minLength": 2, "maxLength": 4},
        "count": {"type": "integer", "title": "Count", "minimum": 1, "maximum": 3},
        "ratio": {"type": "number", "title": "Ratio", "minimum": 0.5, "maximum": 1.5},
        "fast": {"type": "boolean", "title": "Fast"},
        "flavor": {
            "type": "string",
            "title": "Flavor",
            "oneOf": [
                {"const": "vanilla", "title": "Vanilla"},
                {"const": "chocolate", "title": "Chocolate", "description": "Dark"}
            ]
        },
        "toppings": {
            "type": "array",
            "title": "Toppings",
            "minItems": 1,
            "maxItems": 2,
            "items": {"anyOf": [{"const": "nuts", "title": "Nuts"}, {"const": "sprinkles", "title": "Sprinkles"}]}
        },
        "tags": {
            "type": "array",
            "title": "Tags",
            "items": {"type": "string", "enum": ["a", "b"]}
        },
        "note": {"type": "string", "title": "Note"}
    })
}

#[test]
fn properties_become_questions_with_offered_choices_and_leave_empty_only_when_optional() {
    let values = property_values();
    let request = request(
        &values,
        &["name", "count", "ratio", "fast", "flavor", "toppings"],
    );
    let form =
        Form::from_request(&request).unwrap_or_else(|| unreachable!("the form is renderable"));
    let questions = &form.questions;
    assert_eq!(questions.len(), 8);
    let by_text = |text: &str| {
        questions
            .iter()
            .find(|question| question.text == text)
            .unwrap_or_else(|| unreachable!("{text} is asked"))
    };
    let headers: Vec<&str> = questions
        .iter()
        .filter_map(|question| question.header.as_deref())
        .collect();
    assert_eq!(headers, ["Please fill this in"]);
    assert_eq!(by_text("Name").options, Vec::new());
    assert_eq!(
        by_text("Fast")
            .options
            .iter()
            .map(|option| option.label.as_str())
            .collect::<Vec<_>>(),
        ["Yes", "No"]
    );
    assert_eq!(
        by_text("Flavor")
            .options
            .iter()
            .map(|option| option.label.as_str())
            .collect::<Vec<_>>(),
        ["Vanilla", "Chocolate"]
    );
    assert!(by_text("Toppings").multi_select);
    assert_eq!(
        by_text("Toppings")
            .options
            .iter()
            .map(|option| option.label.as_str())
            .collect::<Vec<_>>(),
        ["Nuts", "Sprinkles"]
    );
    assert_eq!(by_text("Note").options.len(), 1);
    assert_eq!(by_text("Note").options[0].label, LEAVE_EMPTY_LABEL);
}

#[test]
fn answers_map_back_to_typed_values_and_optional_fields_omit_their_key() {
    let values = property_values();
    let request = request(
        &values,
        &["name", "count", "ratio", "fast", "flavor", "toppings"],
    );
    let form =
        Form::from_request(&request).unwrap_or_else(|| unreachable!("the form is renderable"));
    let values = content(
        &form,
        &picked(&[
            ("Name", &["Ada"]),
            ("Count", &["2"]),
            ("Ratio", &["1.25"]),
            ("Fast", &["Yes"]),
            ("Flavor", &["Chocolate"]),
            ("Toppings", &["Nuts"]),
            ("Tags", &["a", "b"]),
            ("Note", &[LEAVE_EMPTY_LABEL]),
        ]),
    )
    .unwrap_or_else(|error| unreachable!("the answer is valid: {error:?}"));
    assert_eq!(
        values,
        BTreeMap::from([
            (
                "name".to_owned(),
                ElicitationContentValue::String("Ada".to_owned())
            ),
            ("count".to_owned(), ElicitationContentValue::Integer(2)),
            ("ratio".to_owned(), ElicitationContentValue::Number(1.25)),
            ("fast".to_owned(), ElicitationContentValue::Boolean(true)),
            (
                "flavor".to_owned(),
                ElicitationContentValue::String("chocolate".to_owned())
            ),
            (
                "toppings".to_owned(),
                ElicitationContentValue::StringArray(vec!["nuts".to_owned()])
            ),
            (
                "tags".to_owned(),
                ElicitationContentValue::StringArray(vec!["a".to_owned(), "b".to_owned()])
            ),
        ])
    );
    assert_eq!(
        form.answer(&AskAnswer::Deny {
            message: String::new()
        }),
        Ok(crate::harness::acp::elicitation::declined())
    );
}

#[test]
fn an_invalid_answer_names_what_is_wrong_instead_of_being_accepted() {
    let values = property_values();
    let request = request(
        &values,
        &["name", "count", "ratio", "fast", "flavor", "toppings"],
    );
    let form =
        Form::from_request(&request).unwrap_or_else(|| unreachable!("the form is renderable"));
    let base = |name: &[&str],
                count: &[&str],
                ratio: &[&str],
                fast: &[&str],
                flavor: &[&str],
                toppings: &[&str]| {
        picked(&[
            ("Name", name),
            ("Count", count),
            ("Ratio", ratio),
            ("Fast", fast),
            ("Flavor", flavor),
            ("Toppings", toppings),
            ("Tags", &["a"]),
            ("Note", &[LEAVE_EMPTY_LABEL]),
        ])
    };
    let too_long = base(
        &["Adaaa"],
        &["2"],
        &["1"],
        &["Yes"],
        &["Vanilla"],
        &["Nuts"],
    );
    assert!(form.answer(&too_long).is_err());
    let bad_integer = base(
        &["Ada"],
        &["four"],
        &["1"],
        &["Yes"],
        &["Vanilla"],
        &["Nuts"],
    );
    assert!(form.answer(&bad_integer).is_err());
    let out_of_range = base(&["Ada"], &["4"], &["1"], &["Yes"], &["Vanilla"], &["Nuts"]);
    assert!(form.answer(&out_of_range).is_err());
    let bad_number = base(
        &["Ada"],
        &["2"],
        &["0.1"],
        &["Yes"],
        &["Vanilla"],
        &["Nuts"],
    );
    assert!(form.answer(&bad_number).is_err());
    let bad_boolean = base(
        &["Ada"],
        &["2"],
        &["1"],
        &["Maybe"],
        &["Vanilla"],
        &["Nuts"],
    );
    assert!(form.answer(&bad_boolean).is_err());
    let not_offered = base(&["Ada"], &["2"], &["1"], &["Yes"], &["Mint"], &["Nuts"]);
    assert!(form.answer(&not_offered).is_err());
    let too_few = base(&["Ada"], &["2"], &["1"], &["Yes"], &["Vanilla"], &[]);
    assert!(form.answer(&too_few).is_err());
    let too_many = base(
        &["Ada"],
        &["2"],
        &["1"],
        &["Yes"],
        &["Vanilla"],
        &["Nuts", "Sprinkles", "Nuts"],
    );
    assert!(form.answer(&too_many).is_err());
    let mixed_empty = picked(&[
        ("Name", &["Ada"]),
        ("Count", &["2"]),
        ("Ratio", &["1"]),
        ("Fast", &["Yes"]),
        ("Flavor", &["Vanilla"]),
        ("Toppings", &["Nuts"]),
        ("Tags", &[LEAVE_EMPTY_LABEL, "a"]),
        ("Note", &["hello"]),
    ]);
    assert!(form.answer(&mixed_empty).is_err());
    let missing = picked(&[("Name", &["Ada"])]);
    assert!(form.answer(&missing).is_err());
}

#[test]
fn unknown_properties_are_skipped_or_cancel_the_form_and_titles_stay_unique() {
    assert!(Form::from_request(&request(&json!({}), &[])).is_none());
    assert!(Form::from_request(&request(
        &json!({"future": {"type": "teleport"}}),
        &["future"]
    ))
    .is_none());
    let optional = Form::from_request(&request(
        &json!({
            "future": {"type": "teleport"},
            "first": {"type": "string", "title": "Same"},
            "second": {"type": "string", "title": "Same"},
            "third": {"type": "string", "description": "Same"}
        }),
        &[],
    ))
    .unwrap_or_else(|| unreachable!("the known optional properties remain"));
    let texts: Vec<&str> = optional
        .questions
        .iter()
        .map(|question| question.text.as_str())
        .collect();
    assert_eq!(texts.len(), 3);
    assert!(texts.iter().all(|text| !text.is_empty()));
    let unique: std::collections::HashSet<&str> = texts.iter().copied().collect();
    assert_eq!(unique.len(), 3);
}

#[test]
fn enum_answers_validate_the_resolved_value_and_an_empty_enum_is_not_free_text() {
    let titled = request(
        &json!({
            "color": {
                "type": "string",
                "title": "Color",
                "minLength": 4,
                "maxLength": 4,
                "oneOf": [
                    {"const": "red", "title": "Long label"},
                    {"const": "blue", "title": "Blue"},
                    {"const": "green", "title": "Green"}
                ]
            }
        }),
        &["color"],
    );
    let form =
        Form::from_request(&titled).unwrap_or_else(|| unreachable!("the form is renderable"));
    let answer = |label: &str| form.answer(&picked(&[("Color", &[label])]));
    assert!(answer("Long label").is_err());
    assert!(answer("Green").is_err());
    assert!(answer("Blue").is_ok());

    let plain = request(
        &json!({"size": {"type": "string", "title": "Size", "minLength": 2, "enum": ["s", "xl"]}}),
        &["size"],
    );
    let plain =
        Form::from_request(&plain).unwrap_or_else(|| unreachable!("the form is renderable"));
    assert!(plain.answer(&picked(&[("Size", &["s"])])).is_err());
    assert!(plain.answer(&picked(&[("Size", &["xl"])])).is_ok());

    for enum_property in [
        json!({"type": "string", "enum": []}),
        json!({"type": "string", "oneOf": []}),
    ] {
        assert!(
            Form::from_request(&request(&json!({"choice": enum_property}), &["choice"])).is_none()
        );
        assert!(Form::from_request(&request(&json!({"choice": enum_property}), &[])).is_none());
    }
    let mixed = Form::from_request(&request(
        &json!({
            "empty": {"type": "string", "enum": []},
            "name": {"type": "string", "title": "Name"}
        }),
        &[],
    ))
    .unwrap_or_else(|| unreachable!("the known optional property remains"));
    assert_eq!(mixed.questions.len(), 1);
    assert_eq!(mixed.questions[0].text, "Name");
}

#[test]
fn a_required_key_missing_from_the_properties_cancels_the_form() {
    assert!(Form::from_request(&request(
        &json!({"name": {"type": "string"}}),
        &["name", "ghost"]
    ))
    .is_none());
}

#[test]
fn the_leave_empty_option_is_unlikely_text_and_distinct_from_real_options() {
    assert_eq!(LEAVE_EMPTY_LABEL, "(Leave this field empty)");
    let form = Form::from_request(&request(
        &json!({
            "choice": {
                "type": "string",
                "title": "Choice",
                "oneOf": [{"const": "yes", "title": "(Leave this field empty)"}]
            },
            "note": {"type": "string", "title": "Note"}
        }),
        &[],
    ))
    .unwrap_or_else(|| unreachable!("the form is renderable"));
    let by_text = |text: &str| {
        form.questions
            .iter()
            .find(|question| question.text == text)
            .unwrap_or_else(|| unreachable!("{text} is asked"))
    };
    let choice_labels: Vec<&str> = by_text("Choice")
        .options
        .iter()
        .map(|option| option.label.as_str())
        .collect();
    assert_eq!(
        choice_labels,
        ["(Leave this field empty)", "(Leave this field empty) (2)"]
    );
    let leave = choice_labels[1].to_owned();
    let values = content(
        &form,
        &picked(&[
            ("Choice", &["(Leave this field empty)"]),
            ("Note", &[LEAVE_EMPTY_LABEL]),
        ]),
    )
    .unwrap_or_else(|error| unreachable!("the answer is valid: {error:?}"));
    assert_eq!(
        values,
        BTreeMap::from([(
            "choice".to_owned(),
            ElicitationContentValue::String("yes".to_owned())
        )])
    );
    let omitted = content(
        &form,
        &picked(&[("Choice", &[leave.as_str()]), ("Note", &["hello"])]),
    )
    .unwrap_or_else(|error| unreachable!("the answer is valid: {error:?}"));
    assert_eq!(
        omitted,
        BTreeMap::from([(
            "note".to_owned(),
            ElicitationContentValue::String("hello".to_owned())
        )])
    );
}

#[test]
fn reasked_questions_put_the_reason_on_the_faulty_question_and_keep_the_message() {
    let form = Form::from_request(&request(
        &json!({
            "a": {"type": "integer", "title": "First", "maximum": 3},
            "b": {"type": "string", "title": "Second"}
        }),
        &["a", "b"],
    ))
    .unwrap_or_else(|| unreachable!("the form is renderable"));
    let first_fault = form
        .answer(&picked(&[("First", &["9"]), ("Second", &["ok"])]))
        .err()
        .unwrap_or_else(|| unreachable!("the answer is invalid"));
    assert_eq!(first_fault.question, 0);
    let questions = form.reasked(&first_fault);
    let first = questions[0].header.as_deref().unwrap_or_default();
    assert!(first.contains("Please fill this in"), "{first}");
    assert!(first.contains("above its maximum"), "{first}");
    assert!(questions[1].header.is_none());

    let second_fault = form
        .answer(&picked(&[("First", &["2"]), ("Second", &[])]))
        .err()
        .unwrap_or_else(|| unreachable!("the answer is invalid"));
    assert_eq!(second_fault.question, 1);
    let questions = form.reasked(&second_fault);
    assert_eq!(questions[0].header.as_deref(), Some("Please fill this in"));
    assert!(questions[1]
        .header
        .as_deref()
        .is_some_and(|header| header.contains("Second")));
    assert!(form
        .answer(&picked(&[("First", &["2"]), ("Second", &["ok"])]))
        .is_ok());
}
