use crate::{ui, ui::theme::color};
use rune::{el, text, El, TextStyle, Tx};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

pub(crate) const TITLE: &str = "Toggle FPS";
const PERIOD: Duration = Duration::from_secs(1);
const WIDTH: f32 = 76.;
const HEIGHT: f32 = 24.;
const GAP: f32 = 12.;

#[derive(Default)]
pub(crate) struct Meter(Option<Sample>);

struct Sample {
    since: Instant,
    frames: Cell<u32>,
    label: String,
}

impl Meter {
    pub(crate) fn toggle(&mut self) {
        if self.0.take().is_none() {
            self.0 = Some(Sample {
                since: Instant::now(),
                frames: Cell::default(),
                label: "… FPS".into(),
            });
        }
    }

    pub(crate) fn drawn(&self) {
        if let Some(sample) = &self.0 {
            sample.frames.set(sample.frames.get().saturating_add(1));
        }
    }

    pub(crate) fn poll(&mut self, tx: &mut Tx) -> bool {
        let Some(sample) = &mut self.0 else {
            return false;
        };
        let now = Instant::now();
        let changed = sample.measure(now);
        tx.wake_after(PERIOD.saturating_sub(now.duration_since(sample.since)));
        changed
    }

    pub(crate) fn overlay(&self, root: El, width: f32) -> El {
        let Some(sample) = &self.0 else { return root };
        root.child(
            el().key("fps-meter")
                .absolute((width - WIDTH - GAP).max(0.), ui::BAR_HEIGHT + GAP)
                .size(WIDTH, HEIGHT)
                .radius(6.)
                .fill(color(ui::SURFACE))
                .center()
                .inert()
                .child(
                    text(sample.label.clone())
                        .font(TextStyle::new(12., 600.))
                        .color(color(ui::INK)),
                ),
        )
    }
}

impl Sample {
    fn measure(&mut self, now: Instant) -> bool {
        let elapsed = now.duration_since(self.since);
        if elapsed < PERIOD {
            return false;
        }
        self.since = now;
        let rate = f64::from(self.frames.replace(0)) / elapsed.as_secs_f64();
        let next = if rate < 2. {
            "<2 FPS".into()
        } else {
            format!("{rate:.0} FPS")
        };
        if self.label == next {
            return false;
        }
        self.label = next;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{State, WINDOW};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};

    #[test]
    fn draw_count_uses_elapsed_time_and_stops_when_hidden() -> Result<(), &'static str> {
        let mut meter = Meter::default();
        meter.toggle();
        for _ in 0..90 {
            meter.drawn();
        }
        let sample = meter.0.as_mut().ok_or("missing meter")?;
        assert!(!sample.measure(sample.since + PERIOD / 2));
        assert!(sample.measure(sample.since + PERIOD + PERIOD / 2));
        assert_eq!(sample.label, "60 FPS");
        assert!(sample.measure(sample.since + PERIOD));
        sample.frames.set(1);
        assert!(!sample.measure(sample.since + PERIOD));
        meter.toggle();
        meter.drawn();
        assert!(meter.0.is_none());
        Ok(())
    }

    #[test]
    fn palette_and_shortcut_toggle_the_overlay() {
        let mut rt = Runtime::new(State::default(), crate::view, WINDOW, Env::new(true, 1.));
        rt.set_key_platform(rune::KeyPlatform::Mac);
        rt.frame(0.);
        assert!(rt.find("fps-meter").is_none());
        rt.update(crate::shell::commands::open_palette);
        rt.frame(0.);
        for key in [Key::Text(TITLE.into()), Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Mods::NONE,
            });
            rt.frame(0.);
        }
        assert!(rt.find("fps-meter").is_some());
        rt.update(|s, tx| {
            assert!(crate::on_key(
                s,
                &KeyEvent {
                    key: Key::Command('f'),
                    mods: Mods {
                        cmd: true,
                        alt: true,
                        shift: true,
                        ..Mods::NONE
                    }
                },
                tx
            ));
        });
        rt.frame(0.);
        assert!(rt.find("fps-meter").is_none());
    }
}
