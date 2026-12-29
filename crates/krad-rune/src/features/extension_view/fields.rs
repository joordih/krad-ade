use krad_extensions::api::view::{
    Element, Field, FieldKind, FieldValue, InputKind, Node, ViewEvent,
};
use krad_extensions::api::{ActionId, NodeKey};
use rune::{SecretInput, TextEdit};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Slot {
    Node(NodeKey),
    Field { form: NodeKey, field: NodeKey },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Picked {
    Toggle(bool),
    Choice(String),
}

pub(super) enum Text {
    Plain(TextEdit),
    Secret(SecretInput),
}

pub(super) struct Typed {
    given: String,
    sent: String,
    pub(super) kind: InputKind,
    pub(super) text: Text,
}

impl Typed {
    fn new(given: String, kind: InputKind) -> Self {
        let text = match kind {
            InputKind::Text | InputKind::Multiline => Text::Plain(TextEdit::new(given.as_str())),
            InputKind::Secret => Text::Secret(SecretInput::new(given.as_str()).single_line()),
        };
        Self {
            sent: given.clone(),
            given,
            kind,
            text,
        }
    }

    fn read(&self) -> String {
        match &self.text {
            Text::Plain(edit) => edit.text.clone(),
            Text::Secret(secret) => secret.expose_secret(str::to_owned),
        }
    }

    fn give(&mut self, given: String) {
        let is_echo = given == self.sent || given == self.read();
        if !is_echo {
            match &mut self.text {
                Text::Plain(edit) => edit.replace_text(given.as_str()),
                Text::Secret(secret) => secret.replace(given.as_str()),
            }
            self.sent.clone_from(&given);
        }
        self.given = given;
    }

    fn is_sent(&self) -> bool {
        match &self.text {
            Text::Plain(edit) => edit.text == self.sent,
            Text::Secret(secret) => secret.expose_secret(|text| text == self.sent),
        }
    }
}

#[derive(Default)]
pub(super) struct Fields {
    typed: HashMap<Slot, Typed>,
    picked: HashMap<Slot, Picked>,
}

pub(super) fn slot(form: &NodeKey, field: &NodeKey) -> Slot {
    Slot::Field {
        form: form.clone(),
        field: field.clone(),
    }
}

fn found_in(node: &Node, found: &mut Vec<(Slot, Option<(String, InputKind)>)>) {
    match &node.element {
        Element::Input { value, kind, .. } => {
            found.push((Slot::Node(node.key.clone()), Some((value.clone(), *kind))));
        }
        Element::Form { fields, .. } => found.extend(fields.iter().map(|field| {
            let text = match &field.kind {
                FieldKind::Text { value, kind, .. } => Some((value.clone(), *kind)),
                FieldKind::Number { value } => Some((value.to_string(), InputKind::Text)),
                FieldKind::Toggle { .. } | FieldKind::Select { .. } => None,
            };
            (slot(&node.key, &field.key), text)
        })),
        _ => {}
    }
    for child in node.children() {
        found_in(child, found);
    }
}

impl Fields {
    pub(super) fn keep<'a>(&mut self, nodes: impl Iterator<Item = &'a Node>) {
        let mut found = Vec::new();
        for node in nodes {
            found_in(node, &mut found);
        }
        let slots: HashSet<&Slot> = found.iter().map(|(slot, _)| slot).collect();
        self.typed.retain(|slot, _| slots.contains(slot));
        self.picked.retain(|slot, _| slots.contains(slot));
        for (slot, text) in found {
            let Some((given, kind)) = text else { continue };
            match self.typed.get_mut(&slot).filter(|typed| typed.kind == kind) {
                Some(typed) if typed.given == given => {}
                Some(typed) => typed.give(given),
                None => {
                    self.typed.insert(slot, Typed::new(given, kind));
                }
            }
        }
    }

    pub(super) fn typed(&self, slot: &Slot) -> Option<&Typed> {
        self.typed.get(slot)
    }

    pub(super) fn plain_mut(&mut self, slot: &Slot) -> Option<&mut TextEdit> {
        match &mut self.typed.get_mut(slot)?.text {
            Text::Plain(edit) => Some(edit),
            Text::Secret(_) => None,
        }
    }

    pub(super) fn secret_mut(&mut self, slot: &Slot) -> Option<&mut SecretInput> {
        match &mut self.typed.get_mut(slot)?.text {
            Text::Plain(_) => None,
            Text::Secret(secret) => Some(secret),
        }
    }

    pub(super) fn picked(&self, slot: &Slot) -> Option<&Picked> {
        self.picked.get(slot)
    }

    pub(super) fn pick(&mut self, slot: Slot, picked: Picked) {
        self.picked.insert(slot, picked);
    }

    pub(super) fn text_of(&self, node: &NodeKey) -> String {
        let typed = self.typed.get(&Slot::Node(node.clone()));
        typed.map_or_else(String::new, Typed::read)
    }

    pub(super) fn changes(
        &mut self,
        action: impl Fn(&NodeKey) -> Option<ActionId>,
    ) -> Vec<ViewEvent> {
        let mut events = Vec::new();
        for (slot, typed) in &mut self.typed {
            let Slot::Node(node) = slot else { continue };
            if typed.is_sent() {
                continue;
            }
            typed.sent = typed.read();
            if let Some(action) = action(node) {
                let text = typed.sent.clone();
                events.push(ViewEvent::Input { action, text });
            }
        }
        events
    }

    pub(super) fn values(&self, form: &NodeKey, fields: &[Field]) -> BTreeMap<NodeKey, FieldValue> {
        let value = |field: &Field| {
            let slot = slot(form, &field.key);
            let typed = self.typed.get(&slot).map(Typed::read);
            value_of(&field.kind, typed, self.picked.get(&slot))
        };
        fields
            .iter()
            .map(|field| (field.key.clone(), value(field)))
            .collect()
    }
}

fn value_of(kind: &FieldKind, typed: Option<String>, picked: Option<&Picked>) -> FieldValue {
    match (kind, picked) {
        (FieldKind::Toggle { .. }, Some(Picked::Toggle(on)))
        | (FieldKind::Toggle { value: on }, _) => FieldValue::Toggle(*on),
        (FieldKind::Select { .. }, Some(Picked::Choice(value))) => FieldValue::Text(value.clone()),
        (FieldKind::Select { value, .. }, _) => FieldValue::Text(value.clone().unwrap_or_default()),
        (FieldKind::Number { value }, _) => {
            let number = typed.and_then(|text| text.trim().parse().ok());
            FieldValue::Number(
                number
                    .filter(|number: &f64| number.is_finite())
                    .unwrap_or(*value),
            )
        }
        (FieldKind::Text { value, .. }, _) => {
            FieldValue::Text(typed.unwrap_or_else(|| value.clone()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn form(image: &str) -> Result<Node, serde_json::Error> {
        serde_json::from_value(json!({
            "key": "run", "type": "form", "submit": "create", "fields": [
                {"key": "image", "label": "Image", "type": "text", "value": image},
                {"key": "port", "label": "Port", "type": "number", "value": 80.0},
                {"key": "detach", "label": "Detach", "type": "toggle", "value": false},
                {"key": "token", "label": "Token", "type": "text", "kind": "secret"},
                {"key": "restart", "label": "Restart", "type": "select", "value": "no",
                 "options": [{"value": "no", "label": "No"}, {"value": "always", "label": "Always"}]}
            ]
        }))
    }

    fn sent(fields: &Fields, node: &Node) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        let Element::Form { fields: asked, .. } = &node.element else {
            return Err("not a form".into());
        };
        Ok(serde_json::to_value(fields.values(&node.key, asked))?)
    }

    #[test]
    fn a_form_sends_what_was_typed_and_picked_and_the_given_values_of_the_rest() -> TestResult {
        let node = form("nginx")?;
        let mut fields = Fields::default();
        fields.keep(std::iter::once(&node));
        let given = json!({
            "image": "nginx", "port": 80.0, "detach": false, "token": "", "restart": "no"
        });
        assert_eq!(sent(&fields, &node)?, given);
        let of =
            |name: &str| Ok::<_, krad_extensions::api::IdError>(slot(&node.key, &name.parse()?));
        "redis".clone_into(&mut fields.plain_mut(&of("image")?).ok_or("no image")?.text);
        "nope".clone_into(&mut fields.plain_mut(&of("port")?).ok_or("no port")?.text);
        fields.pick(of("detach")?, Picked::Toggle(true));
        fields.pick(of("restart")?, Picked::Choice("always".into()));
        assert!(fields.plain_mut(&of("token")?).is_none());
        fields.keep(std::iter::once(&node));
        let changed = json!({
            "image": "redis", "port": 80.0, "detach": true, "token": "", "restart": "always"
        });
        assert_eq!(sent(&fields, &node)?, changed);
        fields.keep(std::iter::once(&form("alpine")?));
        assert_eq!(sent(&fields, &node)?["image"], "alpine");
        fields.keep(std::iter::empty());
        assert!(fields.typed.is_empty() && fields.picked.is_empty());
        Ok(())
    }

    #[test]
    fn an_input_tells_each_change_once() -> TestResult {
        let node: Node = serde_json::from_value(
            json!({"key": "filter", "type": "input", "action": "filter", "value": ""}),
        )?;
        let mut fields = Fields::default();
        fields.keep(std::iter::once(&node));
        let action = |_: &NodeKey| "filter".parse().ok();
        assert_eq!(fields.changes(action), []);
        let edit = fields.plain_mut(&Slot::Node(node.key.clone()));
        "web".clone_into(&mut edit.ok_or("no field")?.text);
        let event = ViewEvent::Input {
            action: "filter".parse()?,
            text: "web".to_owned(),
        };
        assert_eq!(fields.changes(action), [event]);
        assert_eq!(fields.changes(action), []);
        assert_eq!(fields.text_of(&node.key), "web");
        Ok(())
    }
}
