use super::{col, El, Inspector};
use crate::ui::motion::critical;
use rune::Transition;

const FACE_SECONDS: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Face {
    Read,
    Edit,
    Inspector(Inspector),
}

impl Face {
    fn key(self) -> String {
        match self {
            Self::Read => "note-face-read".into(),
            Self::Edit => "note-face-edit".into(),
            Self::Inspector(mode) => format!("inspector-face-{mode:?}"),
        }
    }
}

pub(super) fn face(face: Face, reduced: bool, content: El) -> El {
    let wrapper = col()
        .key(face.key())
        .grow(1.)
        .min_h(0.)
        .min_w(0.)
        .child(content);
    if reduced {
        return wrapper.transition(Transition::none());
    }
    wrapper
        .transition(Transition::opacity())
        .transition_motion(critical(FACE_SECONDS), critical(FACE_SECONDS))
}

#[cfg(test)]
mod tests {
    use super::FACE_SECONDS;
    use crate::{
        features::notes::{load, VAULT_DIR},
        test_support::press,
        State, WINDOW,
    };
    use krad_domain::{new_uuid, EnvironmentData, EnvironmentName};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use std::{
        fs,
        path::PathBuf,
        time::{Duration, Instant},
    };

    const STEP: f64 = 0.05;
    const MAX_TABS: usize = 400;
    const SPACE: &str = " ";

    struct Project(PathBuf);

    impl Drop for Project {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.0) {
                assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
            }
        }
    }

    fn notes(reduced: bool) -> Result<(Project, Runtime<State>), Box<dyn std::error::Error>> {
        let project = Project(std::env::temp_dir().join(format!("krad-note-faces-{}", new_uuid())));
        let dir = project.0.join(VAULT_DIR);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("guide.md"), "# Guide\n## Overview\n")?;
        fs::write(dir.join("other.md"), "# Other\n[[Guide]]\n")?;
        let model = load(&project.0)?;
        let mut env = EnvironmentData::empty(EnvironmentName::new("local".into()));
        env.add_group(project.0.clone(), None);
        let mut state = State::default();
        state.home.bridge = crate::runtime::bridge::Bridge::for_project(env.clone())?;
        state.home.set_notes(model, env);
        let mut rt = Runtime::new(
            state,
            crate::view,
            WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.set_system_reduced_motion(reduced);
        rt.frame(0.);
        wait_for(&mut rt, "Edit");
        Ok((project, rt))
    }

    fn wait_for(rt: &mut Runtime<State>, key: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while rt.find(key).is_none() {
            assert!(Instant::now() < deadline, "Missing {key}");
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.01);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn opacity(rt: &Runtime<State>, key: &str) -> Option<f32> {
        rt.presented(key).map(|(_, opacity)| opacity)
    }

    fn settle(rt: &mut Runtime<State>) {
        let mut elapsed = 0.;
        while elapsed <= f64::from(FACE_SECONDS) + STEP {
            rt.frame(STEP);
            elapsed += STEP;
        }
    }

    fn focused(rt: &Runtime<State>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|element| element.focused && !element.exiting)
            .and_then(|element| element.key)
    }

    fn draft_shows(rt: &Runtime<State>, source: &str, text: &str) -> bool {
        rt.elements().into_iter().any(|element| {
            element.key.as_deref() == Some(source)
                && element
                    .text
                    .as_deref()
                    .is_some_and(|shown| shown.contains(text))
        })
    }

    fn key(rt: &mut Runtime<State>, key: Key) {
        chord(rt, key, Mods::default());
    }

    fn chord(rt: &mut Runtime<State>, key: Key, mods: Mods) {
        rt.key(KeyEvent { key, mods });
        rt.frame(STEP);
    }

    fn assert_cross_fading(rt: &Runtime<State>, entering: &str, leaving: &str) {
        let entering = opacity(rt, entering);
        let leaving = opacity(rt, leaving);
        assert!(
            entering.is_some_and(|value| value > 0. && value < 1.),
            "entering face at {entering:?}"
        );
        assert!(
            leaving.is_some_and(|value| value > 0. && value < 1.),
            "leaving face at {leaving:?}"
        );
    }

    #[test]
    fn read_and_edit_cross_fade_without_losing_the_draft() -> Result<(), Box<dyn std::error::Error>>
    {
        let (_project, mut rt) = notes(false)?;
        assert_eq!(opacity(&rt, "note-face-read"), Some(1.));
        press(&mut rt, "Edit");
        let source = format!("source-{VAULT_DIR}/guide.md");
        wait_for(&mut rt, &source);
        assert_cross_fading(&rt, "note-face-edit", "note-face-read");
        settle(&mut rt);
        assert_eq!(opacity(&rt, "note-face-edit"), Some(1.));
        assert_eq!(opacity(&rt, "note-face-read"), None);
        press(&mut rt, &source);
        key(&mut rt, Key::Text("typed".into()));
        assert!(draft_shows(&rt, &source, "typed"));
        press(&mut rt, "Read");
        assert!(rt.find(&source).is_none());
        assert_cross_fading(&rt, "note-face-read", "note-face-edit");
        settle(&mut rt);
        assert_eq!(opacity(&rt, "note-face-edit"), None);
        press(&mut rt, "Edit");
        wait_for(&mut rt, &source);
        assert!(draft_shows(&rt, &source, "typed"));
        Ok(())
    }

    #[test]
    fn inspector_tabs_cross_fade_but_switching_notes_does_not(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (_project, mut rt) = notes(false)?;
        assert_eq!(opacity(&rt, "inspector-face-Backlinks"), Some(1.));
        press(&mut rt, "Outline");
        assert_cross_fading(&rt, "inspector-face-Outline", "inspector-face-Backlinks");
        settle(&mut rt);
        assert_eq!(opacity(&rt, "inspector-face-Outline"), Some(1.));
        assert_eq!(opacity(&rt, "inspector-face-Backlinks"), None);
        press(&mut rt, "other.md");
        assert_eq!(opacity(&rt, "inspector-face-Outline"), Some(1.));
        assert_eq!(opacity(&rt, "note-face-read"), Some(1.));
        Ok(())
    }

    #[test]
    fn reduced_motion_swaps_faces_at_once() -> Result<(), Box<dyn std::error::Error>> {
        let (_project, mut rt) = notes(true)?;
        press(&mut rt, "Graph");
        assert_eq!(opacity(&rt, "inspector-face-Graph"), Some(1.));
        assert_eq!(opacity(&rt, "inspector-face-Backlinks"), None);
        press(&mut rt, "Edit");
        wait_for(&mut rt, &format!("source-{VAULT_DIR}/guide.md"));
        assert_eq!(opacity(&rt, "note-face-edit"), Some(1.));
        assert_eq!(opacity(&rt, "note-face-read"), None);
        Ok(())
    }

    #[test]
    fn keyboard_mode_switch_keeps_focus_on_the_switch() -> Result<(), Box<dyn std::error::Error>> {
        let (_project, mut rt) = notes(false)?;
        for _ in 0..MAX_TABS {
            if focused(&rt).as_deref() == Some("Edit") {
                break;
            }
            key(&mut rt, Key::Tab);
        }
        assert_eq!(focused(&rt).as_deref(), Some("Edit"));
        key(&mut rt, Key::Text(SPACE.into()));
        assert_eq!(focused(&rt).as_deref(), Some("active-Edit"));
        chord(
            &mut rt,
            Key::Tab,
            Mods {
                shift: true,
                ..Mods::default()
            },
        );
        assert_eq!(focused(&rt).as_deref(), Some("Read"));
        key(&mut rt, Key::Text(SPACE.into()));
        settle(&mut rt);
        assert_eq!(
            rt.state.home.notes_mut().map(|model| model.editing),
            Some(false)
        );
        assert_eq!(focused(&rt).as_deref(), Some("active-Read"));
        Ok(())
    }
}
