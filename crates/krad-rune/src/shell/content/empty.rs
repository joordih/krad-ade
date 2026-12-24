use super::{Environment, Model, State, SURFACE};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{
    shell::{sidebar::FOLDER_PLUS, workspace::FolderAction},
    ui::{
        theme::{color, wash},
        tokens::{icon, ink, label, FG, HOME, MUTED, RAISED, SOFT},
    },
};
use rune::{col, row, text, El, ScrollSpec, TextStyle, Tx};

const TERMINAL: Mark = Mark::new(Glyph::Command, "M2.5 3h11v10h-11zM5 6l2 2-2 2M8.5 10h2.5");
const WIDTH: f32 = 440.;
const PADDING: f32 = 16.;
const SECTION_GAP: f32 = 24.;
const TEXT_GAP: f32 = 6.;
const ACTION_GAP: f32 = 8.;
const ACTION_PADDING: f32 = 12.;
const ACTION_SPACING: f32 = 12.;
const TILE: f32 = 36.;
const TILE_RADIUS: f32 = 8.;
const ICON: f32 = 16.;
const RADIUS: f32 = 10.;
const BORDER: f32 = 0.1;
const HOVER: f32 = 0.06;
const TITLE_TEXT: f32 = 18.;
const TITLE_LINE: f32 = 26.;
const TITLE_WEIGHT: f32 = 600.;
const BODY_TEXT: f32 = 13.;
const DETAIL_TEXT: f32 = 12.;
const KEY: &str = "workspace-empty";
const STATUS: &str = "workspace-empty-status";

fn message(environment: Option<&Environment>, is_wsl: bool) -> (String, &'static str) {
    match environment {
        None => (
            "Create your first workspace".to_owned(),
            "A workspace keeps together the projects you work on at the same time.",
        ),
        Some(env) if env.local => (
            format!("Add a project to {}", env.name),
            "A project is a folder on this computer. Its chats, terminals and changes stay together.",
        ),
        Some(env) if is_wsl => (
            format!("Add a project to {}", env.name),
            "A project is a folder inside this WSL distribution. Its chats and terminals run there.",
        ),
        Some(env) => (
            format!("No projects in {}", env.name),
            "Projects can only be added here to workspaces on this computer.",
        ),
    }
}

fn status(m: &Model) -> Option<&'static str> {
    if m.bridge.read_only() {
        Some("Read only · Reconnect to add projects or workspaces.")
    } else if !m.bridge.connected() {
        Some("Connecting to Krad…")
    } else {
        None
    }
}

fn action(kind: FolderAction) -> El {
    let shape = match kind {
        FolderAction::NewWorkspace => HOME,
        FolderAction::NewWslWorkspace => TERMINAL,
        FolderAction::AddProject | FolderAction::NewWorktree => FOLDER_PLUS,
    };
    row()
        .key(kind.title())
        .label(kind.title())
        .role("button")
        .focusable(true)
        .press_on_return()
        .w_full()
        .items_center()
        .gap(ACTION_SPACING)
        .padding(ACTION_PADDING)
        .radius(RADIUS)
        .border(1., wash().alpha(BORDER))
        .hover_fill(wash().alpha(HOVER))
        .child(
            row()
                .size(TILE, TILE)
                .center()
                .radius(TILE_RADIUS)
                .fill(color(RAISED))
                .child(icon(shape, ICON, FG)),
        )
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .child(label(kind.title(), BODY_TEXT, FG))
                .child(label(kind.detail(), DETAIL_TEXT, MUTED).wrap()),
        )
        .on_press(move |s: &mut State, tx: &mut Tx| s.home.choose_folder(kind, tx))
}

pub(super) fn view(m: &Model, width: f32, height: f32) -> El {
    let environment = m.environment();
    let is_wsl = environment.is_some_and(|env| m.distro_of(env).is_some());
    let (title, detail) = message(environment, is_wsl);
    let heading = col()
        .w_full()
        .gap(TEXT_GAP)
        .child(
            text(title)
                .font(TextStyle::new(TITLE_TEXT, TITLE_WEIGHT).lh(TITLE_LINE))
                .color(ink(FG))
                .wrap(),
        )
        .child(label(detail, BODY_TEXT, SOFT).wrap());
    let actions = col()
        .w_full()
        .gap(ACTION_GAP)
        .children(m.folder_actions().map(action));
    let content = col()
        .key(KEY)
        .w((width - 2. * PADDING).clamp(0., WIDTH))
        .gap(SECTION_GAP)
        .child(heading)
        .child(actions)
        .children(status(m).map(|text| label(text, BODY_TEXT, MUTED).wrap().key(STATUS)));
    col()
        .grow(1.)
        .min_w(0.)
        .radius(RADIUS)
        .fill(color(SURFACE))
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .min_h(height)
                .padding(PADDING)
                .center()
                .child(content),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        runtime::{bridge::Bridge, profile::Profile},
        shell::Load,
        WINDOW,
    };
    use krad_domain::{EnvironmentData, EnvironmentName};
    use rune::{Env, Runtime};
    use std::time::{Duration, Instant};

    const NARROW: f32 = 420.;
    const ADD: &str = "Add project";
    const CREATE: &str = "New workspace";
    const NAME: &str = "workspace";
    const TOLERANCE: f32 = 1.;
    const WAIT: Duration = Duration::from_secs(5);
    const STEP: Duration = Duration::from_millis(5);

    fn scene(environments: Vec<Environment>, bridge: Bridge, width: f32) -> Runtime<State> {
        rune::ensure_el_hooks();
        let mut state = State::default();
        state.home.bridge = bridge;
        state.home.profile = Load::Ready(Profile {
            environments,
            ..Profile::default()
        });
        let mut rt = Runtime::new(state, crate::view, (width, WINDOW.1), Env::new(true, 1.));
        rt.set_strict_keys(true);
        rt.frame(0.);
        rt
    }

    fn wait_for(rt: &mut Runtime<State>, key: &str) {
        let deadline = Instant::now() + WAIT;
        while rt.find(key).is_none() {
            assert!(Instant::now() < deadline, "Missing {key}");
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(crate::test_support::FRAME);
            std::thread::sleep(STEP);
        }
    }

    fn empty() -> EnvironmentData {
        EnvironmentData::empty(EnvironmentName::new(NAME.to_owned()))
    }

    #[test]
    fn an_empty_workspace_offers_centered_actions_that_fit_any_width(
    ) -> Result<(), Box<dyn std::error::Error>> {
        for width in [NARROW, WINDOW.0] {
            let bridge = Bridge::for_project(empty())?;
            let mut rt = scene(vec![empty().into()], bridge, width);
            wait_for(&mut rt, ADD);
            let (content, _) = rt.presented(KEY).ok_or("missing content")?;
            assert!((content[0] * 2. + content[2] - width).abs() <= TOLERANCE);
            let (add, _) = rt.presented(ADD).ok_or("missing project action")?;
            let (create, _) = rt.presented(CREATE).ok_or("missing workspace action")?;
            assert!(add[1] + add[3] <= create[1]);
            assert!(rt.find(STATUS).is_none());
        }
        Ok(())
    }

    #[test]
    fn an_offline_workspace_says_why_it_offers_nothing() {
        let rt = scene(vec![empty().into()], Bridge::disconnected(), WINDOW.0);
        assert!(rt.find(STATUS).is_some());
        assert!(rt.find(ADD).is_none());
        assert!(rt.find(CREATE).is_none());
    }

    #[test]
    fn the_message_names_what_is_missing() {
        let local = Environment {
            name: NAME.to_owned(),
            local: true,
            ..Environment::default()
        };
        let remote = Environment {
            local: false,
            ..local.clone()
        };
        assert_eq!(message(None, false).0, "Create your first workspace");
        assert_eq!(message(Some(&local), false).0, "Add a project to workspace");
        assert_eq!(message(Some(&remote), false).0, "No projects in workspace");
        assert_eq!(message(Some(&remote), true).0, "Add a project to workspace");
    }
}
