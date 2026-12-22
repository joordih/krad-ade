use crate::State;
use krad_domain::TextScale;
use rune::{Cx, El, Provided};
pub(crate) fn chat() -> f32 {
    rune::provided::<TextScale>().map_or(1., |scale| scale.as_f32())
}

struct Baselines {
    inter_label: f32,
    inter_caption: f32,
    inter_body: f32,
    inter_heading: f32,
    inter_title: f32,
    plex_small: f32,
    plex_caption: f32,
    plex_code: f32,
    plex_block: f32,
}

fn correction(size: f32, height: f32, ascent: f32, descent: f32) -> f32 {
    let baseline = |scale: f32| {
        let pixels = size * scale;
        (height * scale + (pixels * ascent).round() - (pixels * descent).round()).div_euclid(2.)
    };
    baseline(1.) - baseline(2.) / 2.
}

pub(crate) struct Typography(Provided<Baselines>);

impl Default for Typography {
    fn default() -> Self {
        let inter = |size| correction(size, 20., 1984. / 2048., 494. / 2048.);
        let plex = |size| correction(size, 20., 1.025, 0.275);
        Self(Provided::new(Baselines {
            inter_label: inter(13.),
            inter_caption: inter(12.5),
            inter_body: inter(13.5),
            inter_heading: inter(16.),
            inter_title: inter(24.),
            plex_small: plex(12.),
            plex_caption: plex(12.5),
            plex_code: plex(13.),
            plex_block: correction(13., 21., 1.025, 0.275),
        }))
    }
}

impl Typography {
    pub(crate) fn view(&self, cx: &mut Cx<State>, build: impl FnOnce(&mut Cx<State>) -> El) -> El {
        if (cx.env().scale - 2.).abs() < f32::EPSILON {
            cx.provide(&self.0, build)
        } else {
            build(cx)
        }
    }
}

pub(crate) fn label_offset(size: f32) -> f32 {
    match size {
        13. => rune::provided::<Baselines>().map_or(0., |b| b.inter_label),
        13.5 => rune::provided::<Baselines>().map_or(0., |b| b.inter_body),
        16. => rune::provided::<Baselines>().map_or(0., |b| b.inter_heading),
        24. => rune::provided::<Baselines>().map_or(0., |b| b.inter_title),
        12.5 => rune::provided::<Baselines>().map_or(0., |b| b.inter_caption),
        _ => 0.,
    }
}

pub(crate) fn code_block_offset() -> f32 {
    rune::provided::<Baselines>().map_or(0., |b| b.plex_block)
}

pub(crate) fn code_offset(size: f32) -> f32 {
    match size {
        12. => rune::provided::<Baselines>().map_or(0., |b| b.plex_small),
        12.5 => rune::provided::<Baselines>().map_or(0., |b| b.plex_caption),
        13. => rune::provided::<Baselines>().map_or(0., |b| b.plex_code),
        _ => 0.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::widgets::{compact_body, label, mono, WHITE};
    use rune::{col, Env, Runtime};

    fn sample(state: &State, cx: &mut Cx<State>) -> El {
        state.typography.view(cx, |_| {
            col()
                .child(label("bus.rs", 13., WHITE).key("file"))
                .child(label("src", 12.5, WHITE).key("folder"))
                .child(mono("fn main()", 13., WHITE).key("code"))
                .child(compact_body("Summary", WHITE).key("summary"))
                .child(mono("+140", 12., WHITE).key("delta"))
                .child(mono("picker/mod.rs", 12.5, WHITE).key("path"))
                .child(label("General", 13.5, WHITE).key("section"))
                .child(label("Notifications", 16., WHITE).key("heading"))
                .child(label("Runtime", 24., WHITE).key("title"))
                .child(
                    mono("code", 13., WHITE)
                        .font(rune::TextStyle::new(13., 400.).mono().lh(21.))
                        .offset(0., code_block_offset())
                        .key("block"),
                )
        })
    }

    #[test]
    fn retina_snaps_baselines_without_moving_the_next_row() {
        for scale in [1., 1.5, 2.] {
            let mut rt = Runtime::new(
                State::default(),
                sample,
                (240., 220.),
                Env::new(true, scale),
            );
            rt.frame(0.);
            let height = |key| rt.presented(key).map(|(rect, _)| (rect[1], rect[3]));
            let pixel = if scale > 1.5 { 0.5 } else { 0. };
            assert_eq!(height("file"), Some((pixel, 20.)));
            assert_eq!(height("folder"), Some((20. - pixel, 20.)));
            assert_eq!(height("code"), Some((40. - 2. * pixel, 20.)));
            assert_eq!(height("summary"), Some((60., 19.)));
            assert_eq!(height("delta"), Some((79. - pixel, 20.)));
            assert_eq!(height("path"), Some((99. + pixel, 20.)));
            assert_eq!(height("section"), Some((119. + pixel, 20.)));
            assert_eq!(height("heading"), Some((139. + pixel, 20.)));
            assert_eq!(height("title"), Some((159. - pixel, 20.)));
            assert_eq!(height("block"), Some((179. - pixel, 21.)));
        }
    }
}
