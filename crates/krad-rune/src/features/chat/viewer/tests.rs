use super::{
    view::{title, CLOSE, COPY, NEXT, OPEN, PREVIOUS},
    *,
};
use crate::{
    test_support::{focused, key as press_key, press, FRAME},
    ui::thumbnail::Gallery,
};
use rune::{ClipboardImage, Env, GesturePhase, MagnifyEvent, Mods, Runtime};
use std::time::{Duration, Instant};

const WINDOW: (f32, f32) = (1200., 900.);
const PICTURE: &str = "image-viewer-picture";
const DEADLINE: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(2);

fn drawn(width: u32, height: u32) -> Source {
    let pixels = [9, 9, 9, 255].repeat((width * height) as usize);
    let image = ClipboardImage::from_rgba(width, height, &pixels);
    Source::Bytes(image.as_ref().map_or(&[][..], ClipboardImage::png).into())
}

fn photo(name: &str, source: Source) -> Photo {
    Photo {
        name: name.into(),
        source,
    }
}

fn showing(photos: &[Photo]) -> Runtime<State> {
    let mut rt = Runtime::new(
        State::default(),
        crate::view,
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_strict_keys(true);
    rt.set_system_reduced_motion(true);
    let photos: Rc<[Photo]> = photos.into();
    rt.update(move |s, tx| {
        s.gallery = Some(Provided::new(Gallery::new(Arc::new(|| {}))));
        open(s, photos, 0, Some("opener".into()), tx);
    });
    rt.frame(FRAME);
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<State>) {
    let started = Instant::now();
    while viewer(rt).message() == Some(LOADING) {
        assert!(started.elapsed() < DEADLINE);
        std::thread::sleep(POLL);
    }
    rt.update(|_, _| {});
    rt.frame(FRAME);
}

fn viewer(rt: &Runtime<State>) -> &Viewer {
    let Some(viewer) = rt.state.home.viewer.as_deref() else {
        unreachable!("the viewer is closed");
    };
    viewer
}

fn bounds(rt: &Runtime<State>) -> [f32; 4] {
    let viewer = viewer(rt);
    let area = viewer.area(viewer.stage);
    area.map_or([0.; 4], |area| viewer.lens.bounds(area))
}

fn middle(rt: &Runtime<State>, key: &str) -> (f32, f32) {
    let point = rt.find(key);
    assert!(point.is_some(), "missing {key}");
    point.unwrap_or_default()
}

fn click(rt: &mut Runtime<State>, (x, y): (f32, f32)) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
}

fn wheel(rt: &mut Runtime<State>, mods: Mods, dx: f32, dy: f32) {
    let (x, y) = middle(rt, STAGE);
    let mut event = WheelEvent::default();
    (event.dx, event.dy, event.x, event.y) = (dx, dy, x, y);
    event.mods = mods;
    event.phase = GesturePhase::Moved;
    event.precise = true;
    rt.wheel_event(event);
    rt.frame(FRAME);
}

#[test]
fn a_click_zooms_in_and_back_and_a_click_outside_closes() {
    let mut rt = showing(&[photo("shot.png", drawn(400, 200))]);
    let fitted = bounds(&rt);
    let picture = middle(&rt, PICTURE);
    click(&mut rt, picture);
    assert!((bounds(&rt)[2] - 2. * fitted[2]).abs() < 0.01);
    click(&mut rt, picture);
    assert_eq!(bounds(&rt), fitted);
    click(&mut rt, (30., WINDOW.1 - 30.));
    assert!(rt.state.home.viewer.is_none());
    assert!(rt.find("image-viewer").is_none());
}

#[test]
fn a_drag_pans_a_zoomed_picture_without_toggling_it() {
    let mut rt = showing(&[photo("shot.png", drawn(1600, 1600))]);
    press_key(&mut rt, Key::Enter);
    let before = bounds(&rt);
    let (x, y) = middle(&rt, STAGE);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 30., y + 20.);
    rt.pointer_up(x + 30., y + 20.);
    rt.frame(FRAME);
    let after = bounds(&rt);
    assert_eq!(after[2..], before[2..]);
    assert!((after[0] - before[0] - 30.).abs() < 0.01);
    assert!((after[1] - before[1] - 20.).abs() < 0.01);
}

#[test]
fn the_wheel_pans_and_with_the_command_key_zooms() {
    let mut rt = showing(&[photo("shot.png", drawn(1600, 1600))]);
    let fitted = bounds(&rt);
    let command = Mods {
        cmd: true,
        ..Mods::default()
    };
    wheel(&mut rt, command, 0., 100.);
    let near = bounds(&rt);
    assert!(near[2] > 2. * fitted[2]);
    wheel(&mut rt, Mods::default(), 0., -25.);
    assert!((bounds(&rt)[1] - near[1] + 25.).abs() < 0.01);
}

#[test]
fn keys_zoom_reset_and_move_through_the_pictures() {
    let mut rt = showing(&[
        photo("one.png", drawn(400, 200)),
        photo("two.png", drawn(300, 300)),
    ]);
    let fitted = bounds(&rt);
    press_key(&mut rt, Key::Text("+".into()));
    assert!((bounds(&rt)[2] - KEY_ZOOM * fitted[2]).abs() < 0.01);
    press_key(&mut rt, Key::Text("0".into()));
    assert_eq!(bounds(&rt), fitted);
    press_key(&mut rt, Key::Right);
    settle(&mut rt);
    assert_eq!(title(viewer(&rt)), "two.png (2/2)");
    press_key(&mut rt, Key::Right);
    assert_eq!(title(viewer(&rt)), "one.png (1/2)");
    press(&mut rt, PREVIOUS);
    assert_eq!(viewer(&rt).at, 1);
    press(&mut rt, NEXT);
    assert_eq!(viewer(&rt).at, 0);
}

#[test]
fn arrows_pan_once_the_picture_overflows() {
    let mut rt = showing(&[
        photo("one.png", drawn(1600, 1600)),
        photo("two.png", drawn(300, 300)),
    ]);
    press_key(&mut rt, Key::Text("+".into()));
    press_key(&mut rt, Key::Text("+".into()));
    let before = bounds(&rt);
    press_key(&mut rt, Key::Right);
    assert_eq!(viewer(&rt).at, 0);
    assert!((before[0] - bounds(&rt)[0] - KEY_PAN).abs() < 0.01);
}

#[test]
fn escape_closes_and_keeps_shortcuts_from_the_app_behind() {
    let mut rt = showing(&[photo("shot.png", drawn(40, 20))]);
    assert_eq!(focused(&rt).as_deref(), Some(STAGE));
    press_key(&mut rt, Key::Command('n'));
    assert!(rt.state.home.viewer.is_some());
    press_key(&mut rt, Key::Escape);
    assert!(rt.state.home.viewer.is_none());
}

#[test]
fn a_missing_picture_says_so_and_can_still_be_left() {
    let gone = Source::File(PathBuf::from("/missing/krad/shot.png"));
    let mut rt = showing(&[photo("shot.png", gone)]);
    assert!(rt.a11y_json().contains(UNAVAILABLE));
    assert!(rt.find(COPY).is_none());
    press(&mut rt, CLOSE);
    assert!(rt.state.home.viewer.is_none());
}

#[test]
fn a_click_off_centre_and_a_pinch_keep_their_point_in_place() {
    let mut rt = showing(&[photo("shot.png", drawn(1600, 1600))]);
    let (x, y) = middle(&rt, STAGE);
    let at = (x + 100., y - 150.);
    let share = |rt: &Runtime<State>| {
        let [left, top, w, h] = bounds(rt);
        [
            (at.0 - left) / w,
            (at.1 - crate::ui::BAR_HEIGHT - view::BAR - top) / h,
        ]
    };
    let fitted = share(&rt);
    let same = |rt: &Runtime<State>| {
        share(rt)
            .into_iter()
            .zip(fitted)
            .all(|(now, before)| (now - before).abs() < 0.001)
    };
    click(&mut rt, at);
    assert!(!viewer(&rt).lens.is_fitted());
    assert!(same(&rt));
    rt.magnify_event(MagnifyEvent::new(0.5).at(at.0, at.1));
    rt.frame(FRAME);
    assert!(same(&rt));
}

#[test]
fn two_quick_steps_still_load_the_picture() {
    let mut rt = showing(&[
        photo("one.png", drawn(400, 200)),
        photo("two.png", drawn(300, 300)),
    ]);
    rt.update(|s, tx| {
        for pressed in [Key::Right, Key::Right, Key::Text("+".into())] {
            let event = KeyEvent {
                key: pressed,
                mods: Mods::default(),
            };
            assert_eq!(key(s, &event, tx), Some(true));
        }
    });
    settle(&mut rt);
    assert_eq!(viewer(&rt).message(), None);
    assert!(rt.find(PICTURE).is_some());
}

#[test]
fn a_larger_stage_forgets_the_travel_it_no_longer_has() {
    let mut rt = showing(&[photo("shot.png", drawn(1600, 1600))]);
    press_key(&mut rt, Key::Enter);
    rt.update(|s, _| {
        with(s, |viewer| {
            viewer.adjust(|lens, area| lens.panned(area, [0., 5000.]));
            assert!(viewer.lens.offset()[1] > 0.);
            viewer.staged([1200., 5000.]);
            assert!(viewer.lens.offset()[1].abs() < f32::EPSILON);
        });
    });
}

#[test]
fn only_a_file_can_be_opened_in_another_app() {
    let rt = showing(&[photo("pasted.png", drawn(40, 20))]);
    assert!(rt.find(COPY).is_some());
    assert!(rt.find(OPEN).is_none());
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/banner.png");
    let rt = showing(&[photo("banner.png", Source::File(file))]);
    assert!(rt.find(OPEN).is_some());
}
