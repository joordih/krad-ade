use super::{content::caption, workspace::action, Load, Model};
use crate::ui::glyphs::{Glyph, Mark};
use crate::{ui, State};
use krad_update::AppVersion;
use rune::{row, El, Tx};
const BUTTON: &str = "Open available update";
const ARROW: Mark = Mark::new(Glyph::ArrowDown, "M6 2v8M2.5 6.5 6 10l3.5-3.5");
const DARK_BLUE: u32 = 0x12_397d;
const PALE_BLUE: u32 = 0x9e_baff;
const SIZE: f32 = 20.;
const HIT_PADDING: f32 = 4.;
pub(super) const MAX_WIDTH: f32 = 78. + 2. * HIT_PADDING;

#[derive(Default)]
pub(super) struct Button {
    hover: bool,
    focus: bool,
}

pub(super) struct Check {
    message: String,
    release: Option<AppVersion>,
    dismissed: bool,
}

pub(super) fn width(m: &Model) -> f32 {
    if m.update_button.hover || m.update_button.focus {
        MAX_WIDTH
    } else {
        SIZE + 2. * HIT_PADDING
    }
}

pub(super) fn trigger(m: &Model, version: AppVersion) -> El {
    let wide = m.update_button.hover || m.update_button.focus;
    let light = crate::ui::theme::is_light();
    let blue = if light { DARK_BLUE } else { PALE_BLUE };
    let tint = crate::ui::theme::color(blue);
    let alpha = if wide { 0.25 } else { 0.17 };
    row()
        .key(BUTTON)
        .role("button")
        .label(BUTTON)
        .help(BUTTON)
        .focusable(true)
        .press_on_return()
        .size(width(m), SIZE + 2. * HIT_PADDING)
        .center()
        .child(
            row()
                .key("update-pill")
                .size(width(m) - 2. * HIT_PADDING, SIZE)
                .radius(SIZE / 2.)
                .center()
                .gap(4.)
                .fill(tint.alpha(if light { alpha * 0.55 } else { alpha }))
                .children(wide.then(|| crate::ui::tokens::label("Actualizar", 11., blue)))
                .child(crate::ui::tokens::icon(ARROW, 12., blue)),
        )
        .on_hover_change(|s: &mut State, over, _| s.home.update_button.hover = over)
        .on_press(move |s: &mut State, tx: &mut Tx| open_release(s, tx, version))
}

pub(super) const HEIGHT: f32 = 36.;
const DISMISS: &str = "Dismiss update check";

fn status(current: AppVersion, latest: AppVersion) -> String {
    if latest > current {
        format!("Krad {latest} is available · Current version {current}")
    } else {
        format!("Krad {current} is up to date")
    }
}

fn open_release(s: &mut State, tx: &mut Tx, version: AppVersion) {
    let url = format!("https://github.com/joordih/krad-ade/releases/tag/v{version}");
    if tx.open_url(&url).is_err() {
        s.home.update_check = Load::Failed(format!("Could not open {url}"));
    }
}

impl Check {
    fn new(current: AppVersion, latest: AppVersion) -> Self {
        Self {
            message: status(current, latest),
            release: (latest > current).then_some(latest),
            dismissed: false,
        }
    }
}

impl Model {
    pub(super) fn available_release(&self) -> Option<AppVersion> {
        match &self.update_check {
            Load::Ready(check) => check.release,
            _ => None,
        }
    }

    pub(super) fn poll_update_check(&mut self, tx: &mut Tx) -> bool {
        let focused = tx.focused() == Some(BUTTON);
        let changed = focused != self.update_button.focus;
        self.update_button.focus = focused;
        self.update_check.poll(tx) || changed
    }

    pub(super) fn check_updates(&mut self) {
        if matches!(self.update_check, Load::Pending(_)) {
            return;
        }
        self.update_button = Button::default();
        self.update_check.start(|| {
            let current = AppVersion::running().map_err(|error| error.to_string())?;
            krad_update::latest_version()
                .map(|latest| Check::new(current, latest))
                .map_err(|error| format!("Could not check for updates · {error}"))
        });
    }
}

pub(super) fn banner(check: &Load<Check>) -> Option<El> {
    let (message, color) = match check {
        Load::Idle
        | Load::Ready(Check {
            dismissed: true, ..
        }) => return None,
        Load::Pending(_) => ("Checking for updates…", ui::SECONDARY),
        Load::Ready(check) => (check.message.as_str(), ui::INK),
        Load::Failed(text) => (text.as_str(), ui::WAITING),
    };
    let release = match check {
        Load::Ready(check) => check.release,
        _ => None,
    };
    Some(
        row()
            .key("update-check")
            .h(HEIGHT)
            .px(12.)
            .gap(8.)
            .items_center()
            .child(
                caption(message, color)
                    .role("status")
                    .label(message)
                    .help(message)
                    .min_w(0.)
                    .grow(1.)
                    .shrink()
                    .truncate(),
            )
            .children(release.map(|version| {
                action("View release")
                    .press_on_return()
                    .on_press(move |s: &mut State, tx: &mut Tx| open_release(s, tx, version))
            }))
            .child(action(DISMISS).press_on_return().on_press(|s: &mut State| {
                match &mut s.home.update_check {
                    Load::Ready(check) if check.release.is_some() => check.dismissed = true,
                    _ => s.home.update_check = Load::Idle,
                }
            })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::press;
    use rune::{Env, Runtime};

    #[test]
    fn only_a_newer_version_is_announced() -> Result<(), Box<dyn std::error::Error>> {
        let old = "1.0.0".parse()?;
        let new = "1.0.1".parse()?;
        assert!(status(old, new).contains("1.0.1 is available"));
        assert!(status(old, old).contains("up to date"));
        assert!(status(new, old).contains("up to date"));
        Ok(())
    }

    #[test]
    fn pending_check_is_not_repeated_and_dismissal_ignores_late_results() {
        let mut rt = Runtime::new(
            State::default(),
            crate::view,
            crate::WINDOW,
            Env::new(true, 1.),
        );
        rt.frame(0.);
        assert!(rt.find("update-check").is_none());
        assert!(rt.find(BUTTON).is_none());
        let (reply, rx) = std::sync::mpsc::channel();
        rt.state.home.update_check = Load::Pending(rx);
        rt.update(super::super::commands::open_palette);
        rt.update(|s, _| {
            s.palette.query.replace_text("Check for updates");
            s.palette.reset_selection();
        });
        rt.frame(0.);
        rt.key(rune::KeyEvent {
            key: rune::Key::Enter,
            mods: rune::Mods::NONE,
        });
        rt.frame(0.);
        assert!(!rt.state.palette.open);
        assert!(rt.find(BUTTON).is_none());
        assert!(reply.send(Err("done".into())).is_ok());
        press(&mut rt, DISMISS);
        assert!(matches!(rt.state.home.update_check, Load::Idle));
        assert!(reply.send(Err("late".into())).is_err());
    }

    #[test]
    fn update_arrow_expands_to_the_left_without_checking_on_hover(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut rt = rune::Runtime::new(
            State::default(),
            crate::view,
            crate::WINDOW,
            rune::Env::new(true, 1.),
        );
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        let old = "1.0.0".parse()?;
        let new = "1.0.1".parse()?;
        for check in [
            Load::Failed("offline".into()),
            Load::Ready(Check::new(new, new)),
            Load::Ready(Check::new(new, old)),
        ] {
            rt.update(|s, _| s.home.update_check = check);
            rt.frame(0.);
            assert!(rt.find(BUTTON).is_none());
        }
        rt.update(|s, _| s.home.update_check = Load::Ready(Check::new(old, new)));
        rt.frame(0.);
        press(&mut rt, DISMISS);
        rt.settle_all();
        assert!(rt.find("update-check").is_none());
        let (circle, _) = rt.presented("update-pill").ok_or("missing circle")?;
        assert!((circle[2] - SIZE).abs() < 1. && (circle[3] - SIZE).abs() < 1.);
        let (x, y) = rt.find(BUTTON).ok_or("missing button")?;
        rt.pointer_move(x, y);
        rt.frame(0.);
        rt.frame(16.);
        rt.settle_all();
        assert!(
            rt.state.home.update_button.hover,
            "{x} {y} {:?}",
            rt.presented(BUTTON)
        );
        assert_eq!(rt.state.home.available_release(), Some(new));
        assert!(
            rt.presented(BUTTON)
                .is_some_and(|(b, _)| (b[2] - MAX_WIDTH).abs() < 1.),
            "{:?}",
            rt.presented(BUTTON)
        );
        let (pill, _) = rt.presented("update-pill").ok_or("missing pill")?;
        assert!((pill[0] + pill[2] - circle[0] - circle[2]).abs() < 1.);
        assert!((pill[3] - circle[3]).abs() < 1.);
        rt.pointer_move(0., 0.);
        rt.frame(0.);
        assert!(!rt.state.home.update_button.hover);
        Ok(())
    }
}
