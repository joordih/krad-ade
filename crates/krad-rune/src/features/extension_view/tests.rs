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
    Ok(View::new(OpenId::default(), root, PathBuf::new(), now))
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

fn told(view: &mut View, input: ViewInput) -> Result<serde_json::Value, serde_json::Error> {
    serde_json::to_value(view.take(input))
}

#[test]
fn rows_are_asked_for_again_once_the_program_says_they_changed() -> TestResult {
    let now = Instant::now();
    let root = json!({"key": "images", "type": "list", "count": 3, "selection": "many"});
    let mut view = View::new(
        OpenId::default(),
        serde_json::from_value(root)?,
        PathBuf::new(),
        now,
    );
    let wanted = view.wanted_rows();
    assert_eq!(wanted.len(), 1);
    assert_eq!(wanted[0].rows, 0..3);
    assert_eq!(view.wanted_rows(), []);
    let node = |name: &str| json!({"key": name, "type": "text", "text": name});
    let rows = json!([
        {"node": node("nginx"), "menu": [{"action": "remove", "label": "Remove"}]},
        {"node": node("redis")},
        {"node": node("postgres")}
    ]);
    let answer = serde_json::from_value(json!({"kind": "list", "rows": rows}))?;
    view.keep_rows(&wanted[0], Some(answer), now);
    let list: NodeKey = "images".parse()?;
    let choose = |item: &str| -> Result<ViewInput, Box<dyn std::error::Error>> {
        let (list, item) = (list.clone(), item.parse()?);
        Ok(ViewInput::Choose { list, item })
    };
    assert_eq!(
        told(&mut view, choose("nginx")?)?["items"],
        json!(["nginx"])
    );
    let both = told(&mut view, choose("redis")?)?;
    assert_eq!(both["items"], json!(["nginx", "redis"]));
    assert_eq!(
        told(&mut view, choose("nginx")?)?["items"],
        json!(["redis"])
    );
    let menu = |item: &str| -> Result<ViewInput, Box<dyn std::error::Error>> {
        Ok(ViewInput::OpenMenu {
            owner: list.clone(),
            item: item.parse()?,
            spot: MenuSpot::At(1., 1.),
        })
    };
    view.take(menu("redis")?);
    assert!(view.menu().is_none(), "a row without actions has no menu");
    view.take(menu("nginx")?);
    let offered = view.menu().ok_or("no menu")?.offered[0].label.clone();
    assert_eq!(offered, "Remove");
    let invalidate = serde_json::from_value(json!({"op": "invalidate", "key": "images"}))?;
    view.apply(vec![invalidate], now);
    assert_eq!(view.wanted_rows().len(), 1);
    Ok(())
}

#[test]
fn a_table_turns_its_order_when_its_column_is_pressed_again() -> TestResult {
    let root = json!({
        "key": "ports", "type": "table", "count": 0,
        "columns": [{"key": "host", "title": "Host", "sortable": "yes"}],
        "sort": {"column": "host", "order": "ascending"}
    });
    let root = serde_json::from_value(root)?;
    let mut view = View::new(OpenId::default(), root, PathBuf::new(), Instant::now());
    let press = ViewInput::Sort {
        table: "ports".parse()?,
        column: "host".parse()?,
    };
    let first = told(&mut view, press.clone())?;
    assert_eq!(first["sort"]["order"], "descending");
    assert_eq!(told(&mut view, press)?["sort"]["order"], "ascending");
    Ok(())
}
