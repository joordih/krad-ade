mod draw;
mod icons;
mod labels;
mod motion;
mod pictures;
mod slider;
mod style;
#[cfg(test)]
mod tests;

pub(crate) use draw::{message, view};
pub(crate) use icons::shape;
pub(crate) use motion::KeyMove;

use krad_extensions::api::view::{apply, Element, Node, Patch, Slider, ViewEvent};
use krad_extensions::api::NodeKey;
use pictures::Pictures;
use slider::SliderState;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const KEY_PREFIX: &str = "extension-view";

fn key_of(node: &NodeKey) -> String {
    format!("{KEY_PREFIX}-{node}")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SlideInput {
    Press(f64),
    Move(f64),
    Release(f64),
    Cancel,
    Key(KeyMove),
    Width(f32),
}

pub(crate) struct View {
    root: Node,
    folder: PathBuf,
    sliders: HashMap<NodeKey, SliderState>,
    pictures: Pictures,
}

fn sliders<'a>(node: &'a Node, found: &mut Vec<(&'a NodeKey, &'a Slider)>) {
    if let Element::Slider(spec) = &node.element {
        found.push((&node.key, spec));
    }
    for child in node.children() {
        sliders(child, found);
    }
}

fn keys(node: &Node, found: &mut Vec<NodeKey>) {
    found.push(node.key.clone());
    for child in node.children() {
        keys(child, found);
    }
}

impl View {
    pub(crate) fn new(root: Node, folder: PathBuf, now: Instant) -> Self {
        let mut view = Self {
            root,
            folder,
            sliders: HashMap::new(),
            pictures: Pictures::default(),
        };
        view.keep_sliders(&HashSet::new(), now);
        view.pictures.keep(&view.root, &HashSet::new());
        view
    }

    pub(crate) fn apply(&mut self, patches: Vec<Patch>, now: Instant) {
        let mut received = HashSet::new();
        for patch in patches {
            let mut sent = Vec::new();
            if let Patch::Replace { node } | Patch::Insert { node, .. } = &patch {
                keys(node, &mut sent);
            }
            match apply(&mut self.root, patch) {
                Ok(_) => received.extend(sent),
                Err(error) => tracing::debug!(%error, "extension view patch refused"),
            }
        }
        self.keep_sliders(&received, now);
        self.pictures.keep(&self.root, &received);
    }

    fn keep_sliders(&mut self, received: &HashSet<NodeKey>, now: Instant) {
        let mut found = Vec::new();
        sliders(&self.root, &mut found);
        let mut known = std::mem::take(&mut self.sliders);
        for (key, spec) in found {
            let state = match known.remove(key) {
                Some(mut state) => {
                    if received.contains(key) {
                        state.receive(spec.clone(), now);
                    }
                    state
                }
                None => SliderState::new(spec.clone(), now),
            };
            self.sliders.insert(key.clone(), state);
        }
    }

    pub(crate) fn advance(&mut self, now: Instant) {
        for slider in self.sliders.values_mut() {
            slider.refresh(now);
        }
    }

    pub(crate) fn next_step(&self, now: Instant) -> Option<Duration> {
        self.sliders
            .values()
            .filter_map(|slider| slider.next_step(now))
            .min()
    }

    pub(crate) fn slide(
        &mut self,
        key: &NodeKey,
        input: SlideInput,
        now: Instant,
    ) -> Option<ViewEvent> {
        self.sliders.get_mut(key)?.apply(input, now)
    }

    #[cfg(test)]
    pub(crate) fn root_text(&self) -> &str {
        match &self.root.element {
            Element::Text { text, .. } => text,
            _ => "",
        }
    }
}
