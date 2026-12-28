use super::draw::bundled;
use super::*;
use krad_extensions::api::view::Patch;
use serde_json::json;
use std::path::Path;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const SEEK: &str = "seek";

fn slider(value: f64) -> serde_json::Value {
    json!({
        "key": SEEK, "type": "slider", "action": SEEK, "value": value, "max": 200.0,
        "step": 1.0, "format": "duration", "labels": "elapsed_remaining",
        "advancing": {"rate": 1.0}
    })
}

fn view(now: Instant) -> Result<View, serde_json::Error> {
    let root = serde_json::from_value(json!({
        "key": "root", "type": "flex", "direction": "column", "children": [
            {"key": "title", "type": "text", "text": "First"},
            slider(50.0)
        ]
    }))?;
    Ok(View::new(root, PathBuf::new(), now))
}

fn replace(node: &serde_json::Value) -> Result<Patch, serde_json::Error> {
    serde_json::from_value(json!({"op": "replace", "node": node}))
}

fn readings(view: &View) -> Result<(String, String), Box<dyn std::error::Error>> {
    let slider = view.sliders.get(&SEEK.parse()?).ok_or("no slider")?;
    Ok(slider.readings())
}

fn shown(start: &str, end: &str) -> (String, String) {
    (start.to_owned(), end.to_owned())
}

#[test]
fn a_slider_goes_on_by_itself_and_through_changes_of_its_neighbours() -> TestResult {
    let now = Instant::now();
    let mut view = view(now)?;
    assert_eq!(readings(&view)?, shown("0:50", "-2:30"));
    let later = now + Duration::from_secs(10);
    view.apply(
        vec![replace(
            &json!({"key": "title", "type": "text", "text": "Second"}),
        )?],
        later,
    );
    view.advance(later);
    assert_eq!(readings(&view)?, shown("1:00", "-2:20"));
    assert!(view.next_step(later).is_some());
    view.apply(vec![replace(&slider(100.0))?], later);
    assert_eq!(readings(&view)?, shown("1:40", "-1:40"));
    Ok(())
}

#[test]
fn a_drag_is_kept_while_the_program_sends_its_own_value() -> TestResult {
    let now = Instant::now();
    let mut view = view(now)?;
    let key = SEEK.parse()?;
    let pressed = view.slide(&key, SlideInput::Press(0.5), now);
    assert!(matches!(pressed, Some(ViewEvent::SliderChange { value, .. }) if value > 99.));
    view.apply(vec![replace(&slider(51.0))?], now);
    assert_eq!(readings(&view)?, shown("1:40", "-1:40"));
    let released = view.slide(&key, SlideInput::Release(0.75), now);
    assert!(matches!(released, Some(ViewEvent::SliderCommit { value, .. }) if value > 149.));
    assert_eq!(readings(&view)?, shown("2:30", "-0:50"));
    Ok(())
}

#[test]
fn a_patch_for_a_missing_part_changes_nothing_and_a_removed_slider_is_forgotten() -> TestResult {
    let now = Instant::now();
    let mut view = view(now)?;
    let missing = json!({"op": "remove", "key": "nobody"});
    let removed = json!({"op": "remove", "key": SEEK});
    view.apply(vec![serde_json::from_value(missing)?], now);
    assert_eq!(view.sliders.len(), 1);
    view.apply(vec![serde_json::from_value(removed)?], now);
    assert!(view.sliders.is_empty());
    assert_eq!(view.next_step(now), None);
    Ok(())
}

#[test]
fn an_image_is_read_only_from_the_extension_folder() {
    let folder = Path::new("extension");
    let inside = bundled(folder, Path::new("./covers/one.png"));
    assert_eq!(inside, Some(folder.join("./covers/one.png")));
    for outside in ["../other.png", "covers/../../other.png", "/etc/other.png"] {
        assert_eq!(bundled(folder, Path::new(outside)), None, "{outside}");
    }
}
