use super::{DraftRevision, Model};
use crate::features::drafts;
use krad_domain::{NavigationHistory, NavigationPlace, NavigationStep, SessionId};
use rune::Tx;
use std::{collections::HashMap, path::Path};

const JUMP_LINES: u32 = 10;

#[derive(Default)]
struct Trail {
    current: Option<NavigationPlace>,
    jumps: NavigationHistory,
}

#[derive(Default)]
pub(super) struct History {
    sessions: HashMap<Option<SessionId>, Trail>,
    active: Option<SessionId>,
    selected: bool,
    pending_line: Option<usize>,
    cursor: Option<(usize, DraftRevision)>,
    restoring: Option<NavigationPlace>,
}

impl History {
    pub(super) fn select(&mut self) {
        self.selected = true;
        self.restoring = None;
        self.pending_line = None;
        self.cursor = None;
    }

    fn observe(&mut self, next: NavigationPlace, explicit: bool) -> bool {
        let trail = self.sessions.entry(self.active).or_default();
        if let Some(previous) = trail.current.take() {
            if previous.path != next.path
                || previous.line.abs_diff(next.line) > JUMP_LINES
                || (explicit && previous != next)
            {
                trail.jumps.record(previous);
                trail.current = Some(next);
                return true;
            }
        }
        trail.current = Some(next);
        false
    }
}

impl Model {
    pub(crate) fn can_navigate(&self, step: NavigationStep) -> bool {
        self.history
            .sessions
            .get(&self.history.active)
            .is_some_and(|trail| trail.jumps.can_step(step))
    }

    fn restore(&mut self, destination: NavigationPlace, edits: &drafts::Model) {
        self.open_at(
            destination.path.clone(),
            Some(destination.line as usize + 1),
            edits,
        );
        self.history.restoring = Some(destination);
    }

    pub(crate) fn navigate_history(&mut self, step: NavigationStep, edits: &drafts::Model) {
        let Some(trail) = self.history.sessions.get_mut(&self.history.active) else {
            return;
        };
        if let Some(destination) = trail.jumps.step(step, trail.current.clone()) {
            trail.current = Some(destination.clone());
            self.restore(destination, edits);
        }
    }

    pub(crate) fn keep_file_on_session_change(&mut self) {
        if self.selected.is_some() {
            self.history.selected = true;
        }
    }

    pub(crate) fn track_location(
        &mut self,
        root: &Path,
        session: Option<SessionId>,
        edits: &mut drafts::Model,
        tx: &mut Tx,
    ) -> bool {
        if root != self.root {
            return false;
        }
        let switched = self.history.active != session;
        if switched {
            self.history.active = session;
            self.history.cursor = None;
            if !self.history.selected {
                if let Some(destination) = self
                    .history
                    .sessions
                    .get(&session)
                    .and_then(|trail| trail.current.clone())
                {
                    self.restore(destination, edits);
                } else {
                    self.clear_selection();
                    return true;
                }
            }
        }
        let Some(tab) = self.selected.and_then(|i| self.tabs.get(i)) else {
            return false;
        };
        let path = &tab.path;
        let selected = std::mem::take(&mut self.history.selected);
        let restoring = self.history.restoring.take();
        if let Some(line) = self.history.pending_line.take() {
            self.line = Some(line);
        }
        let explicit = selected && self.line.is_some();
        let moved = if explicit && edits.has_draft(path) {
            let line = self.line.unwrap_or(1).saturating_sub(1);
            let column = restoring.as_ref().map_or(0, |place| place.column as usize);
            if edits.move_cursor(path, line, column, tx) {
                self.line = None;
                true
            } else if edits.opening(path) {
                self.history.selected = true;
                self.history.restoring = restoring;
                self.history.pending_line = self.line.take();
                return false;
            } else {
                false
            }
        } else {
            false
        };
        let mut line = self.line.unwrap_or(1).saturating_sub(1);
        let mut column = 0;
        if let Some((edit, revision)) = edits.cursor(path) {
            let cursor = (edit.focus, revision);
            if self.history.cursor == Some(cursor) && !selected && !switched {
                return false;
            }
            self.history.cursor = Some(cursor);
            let before = &edit.text[..edit.focus];
            line = edit.line_of_byte(edit.focus);
            column = before.rsplit('\n').next().map_or(0, |s| s.chars().count());
        } else {
            self.history.cursor = None;
            if !selected && !switched {
                return false;
            }
        }
        let next = NavigationPlace {
            path: path.clone(),
            line: u32::try_from(line).unwrap_or(u32::MAX),
            column: u32::try_from(column).unwrap_or(u32::MAX),
        };
        if restoring.is_some() {
            self.history.sessions.entry(session).or_default().current = Some(next);
        } else if self.history.observe(next, explicit) {
            return true;
        }
        moved || switched
    }
}

pub(super) fn buttons(model: &Model) -> rune::El {
    use crate::{
        ui::widgets::{hair, label, BODY, FAINT},
        State,
    };
    let mut arrows = rune::row().key("editor-navigation");
    for (step, name, symbol) in [
        (NavigationStep::Back, "Navigate back", "‹"),
        (NavigationStep::Forward, "Navigate forward", "›"),
    ] {
        let available = model.can_navigate(step);
        let mut button = rune::row()
            .key(name)
            .label(name)
            .role("button")
            .size(24., 24.)
            .center()
            .radius(5.)
            .child(label(symbol, 18., if available { BODY } else { FAINT }));
        if available {
            button = button
                .focusable(true)
                .hover_fill(hair())
                .on_press(move |s: &mut State| {
                    s.home.editor.navigate_history(step, &s.home.drafts);
                });
        }
        arrows = arrows.child(button);
    }
    arrows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::editor::tests::{runtime, settle, temp_dir},
        test_support::press,
        Page, State,
    };
    use krad_domain::NavigationStep::{Back, Forward};
    use rune::{Key, KeyEvent, KeyPlatform, Mods, Runtime};
    use std::{fs, io};

    fn visit(rt: &mut Runtime<State>, root: &Path, path: &str, line: usize, session: u64) {
        rt.update(|s, tx| {
            s.home
                .editor
                .open_at(path.into(), Some(line), &s.home.drafts);
            s.home
                .editor
                .track_location(root, Some(SessionId(session)), &mut s.home.drafts, tx);
        });
        rt.frame(0.);
    }

    fn key(rt: &mut Runtime<State>, root: &Path, mac: bool, forward: bool) -> bool {
        rt.set_key_platform(if mac {
            KeyPlatform::Mac
        } else {
            KeyPlatform::Linux
        });
        let key = if mac {
            Key::Command('-')
        } else if forward {
            Key::Right
        } else {
            Key::Left
        };
        let mods = Mods {
            ctrl: mac,
            shift: mac && forward,
            alt: !mac,
            ..Mods::NONE
        };
        let mut handled = false;
        rt.update(|s, tx| {
            handled = crate::on_key(s, &KeyEvent { key, mods }, tx);
            s.home
                .editor
                .track_location(root, Some(SessionId(1)), &mut s.home.drafts, tx);
        });
        rt.frame(0.);
        handled
    }

    #[test]
    fn editor_history_retraces_lines_and_drops_forward_on_a_new_jump() -> io::Result<()> {
        let root = temp_dir("history")?;
        fs::write(root.join("a.rs"), "let x = 1;\n".repeat(220))?;
        fs::write(root.join("b.rs"), "fn main() {}")?;
        let mut state = State::default();
        state.home.navigate(Page::Editor);
        let mut rt = runtime(state);
        settle(&mut rt, &root)?;
        visit(&mut rt, &root, "a.rs", 150, 1);
        settle(&mut rt, &root)?;
        assert!(!key(&mut rt, &root, true, false));
        visit(&mut rt, &root, "a.rs", 153, 1);
        visit(&mut rt, &root, "b.rs", 1, 1);
        settle(&mut rt, &root)?;
        press(&mut rt, "Navigate back");
        assert_eq!(rt.state.home.editor.line, Some(153));
        assert!(key(&mut rt, &root, true, false));
        assert_eq!(rt.state.home.editor.line, Some(150));
        assert!(rt.state.home.editor.can_navigate(Forward));
        assert!(key(&mut rt, &root, true, true));
        assert_eq!(rt.state.home.editor.line, Some(153));
        assert!(key(&mut rt, &root, false, true));
        assert_eq!(
            rt.state.home.editor.selected_path(),
            Some(Path::new("b.rs"))
        );
        assert!(key(&mut rt, &root, false, false));
        visit(&mut rt, &root, "a.rs", 30, 1);
        assert!(!key(&mut rt, &root, false, true));
        settle(&mut rt, &root)?;
        fs::remove_dir_all(root)
    }

    #[test]
    fn editor_history_is_scoped_to_session_and_project() -> io::Result<()> {
        let root = temp_dir("scope")?;
        fs::write(root.join("a.rs"), "one\ntwo")?;
        fs::write(root.join("b.rs"), "three")?;
        let mut rt = runtime(State::default());
        settle(&mut rt, &root)?;
        visit(&mut rt, &root, "a.rs", 1, 1);
        visit(&mut rt, &root, "a.rs", 2, 1);
        rt.update(|s, tx| {
            s.home
                .editor
                .track_location(&root, Some(SessionId(2)), &mut s.home.drafts, tx);
            assert!(s.home.editor.selected_path().is_none());
        });
        visit(&mut rt, &root, "b.rs", 1, 2);
        let home = &mut rt.state.home;
        assert!(!home.editor.can_navigate(Back));
        home.editor.track_location(
            &root,
            Some(SessionId(1)),
            &mut home.drafts,
            &mut Tx::default(),
        );
        assert_eq!(home.editor.selected_path(), Some(Path::new("a.rs")));
        assert_eq!(home.editor.line, Some(2));
        assert!(home.editor.can_navigate(Back));
        fs::create_dir(root.join("other"))?;
        settle(&mut rt, &root.join("other"))?;
        assert!(!rt.state.home.editor.can_navigate(Back));
        assert!(!rt.state.home.editor.can_navigate(Forward));
        fs::remove_dir_all(root)
    }
}
