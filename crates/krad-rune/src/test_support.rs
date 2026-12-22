use crate::app::{view, Page, State, WINDOW};
use rune::{Env, Runtime};

pub const FRAME: f64 = 1. / 60.;
pub fn scene(page: Page) -> Runtime<State> {
    let mut state = State::default();
    state.open(page);
    let mut rt = Runtime::new(
        state,
        view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

#[doc = "# Panics\nPanics if the requested control is absent from the current frame."]
pub fn press(rt: &mut Runtime<State>, key: &str) {
    let point = rt.find(key);
    assert!(point.is_some(), "Missing {key}");
    let (x, y) = point.unwrap_or_default();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
}

#[cfg(test)]
pub(crate) fn tab_key(rt: &Runtime<State>, index: usize) -> String {
    use crate::shell::{OpenTab, TabItem};
    rt.state
        .home
        .open_tabs()
        .iter()
        .find(|tab| {
            tab.current && matches!(tab.item, TabItem::Pane { index: at, .. } if at == index)
        })
        .map_or_else(|| format!("missing-tab-{index}"), OpenTab::key)
}

#[cfg(test)]
pub(crate) fn press_tab(rt: &mut Runtime<State>, index: usize) {
    let key = tab_key(rt, index);
    press(rt, &key);
}

#[cfg(test)]
pub(crate) fn press_tab_close(rt: &mut Runtime<State>, index: usize) {
    let key = format!("close-{}", tab_key(rt, index));
    press(rt, &key);
}

#[cfg(test)]
pub(crate) fn draft_key(rt: &Runtime<State>) -> String {
    use crate::shell::{OpenTab, TabItem};
    rt.state
        .home
        .open_tabs()
        .iter()
        .find(|tab| tab.current && matches!(tab.item, TabItem::Draft { .. }))
        .map_or_else(|| "missing-draft".into(), OpenTab::key)
}

#[cfg(test)]
pub(crate) fn relative_top(rt: &Runtime<State>, key: &str, parent: &str) -> f32 {
    rt.presented(key)
        .zip(rt.presented(parent))
        .map_or(f32::NAN, |((rect, _), (panel, _))| rect[1] - panel[1])
}

impl State {
    #[must_use]
    pub fn scene_page(&self) -> Page {
        self.page
    }

    pub fn close_attention(&mut self) {
        self.attention.closed = true;
    }

    #[must_use]
    pub fn attention_closed(&self) -> bool {
        self.attention.closed
    }
}

#[cfg(test)]
pub(crate) use interaction::{chosen, enter, focused, key, semantics};
#[cfg(test)]
mod interaction {
    use super::{Runtime, State, FRAME};
    use rune::{Key, KeyEvent, Mods};
    use serde_json::Value;
    const MAX_TABS: usize = 50;
    pub(crate) fn semantics(rt: &Runtime<State>, key: &str) -> Value {
        let nodes: Vec<Value> = serde_json::from_str(&rt.a11y_json()).unwrap_or_default();
        let suffix = format!("/{key}");
        let node = nodes.into_iter().find(|node| {
            node["p"]
                .as_str()
                .is_some_and(|path| path.ends_with(&suffix))
        });
        assert!(node.is_some(), "Missing {key}");
        node.unwrap_or_default()
    }

    pub(crate) fn focused(rt: &Runtime<State>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|element| element.focused && !element.exiting)
            .and_then(|element| element.key)
    }

    pub(crate) fn key(rt: &mut Runtime<State>, key: Key) {
        rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        rt.frame(FRAME);
    }

    pub(crate) fn enter(rt: &mut Runtime<State>, prefix: &str) -> Option<String> {
        for _ in 0..MAX_TABS {
            if let Some(current) = focused(rt).filter(|current| current.starts_with(prefix)) {
                return Some(current);
            }
            key(rt, Key::Tab);
        }
        None
    }

    pub(crate) fn chosen(rt: &Runtime<State>) -> [bool; 2] {
        ["Files changed", "Terminal"].map(|name| semantics(rt, name)["se"] == true)
    }
}
