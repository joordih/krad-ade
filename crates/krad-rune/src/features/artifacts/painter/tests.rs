use super::*;
use krad_domain::{ArtifactFileMap, ArtifactId, ArtifactInfo, ArtifactVersion};
use rune::{el, Env, Runtime};
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const WAIT: Duration = Duration::from_secs(30);
const STEP: Duration = Duration::from_millis(10);
const VIEWPORT: Viewport = Viewport {
    width: 320.,
    height: 200.,
    scale: 2.,
};

fn content(version: u32, page: &str) -> Result<ArtifactContent, Box<dyn Error>> {
    let version = ArtifactVersion(version);
    Ok(ArtifactContent {
        info: ArtifactInfo {
            id: ArtifactId(1),
            title: "Page".parse()?,
            latest: version,
        },
        version,
        files: ArtifactFileMap::from([(ARTIFACT_ENTRY.parse()?, page.to_owned())]).try_into()?,
    })
}

fn runtime() -> Runtime<Painter> {
    Runtime::new(
        Painter::default(),
        |_, _| el(),
        (VIEWPORT.width, VIEWPORT.height),
        Env::new(true, 1.),
    )
}

fn poll(rt: &mut Runtime<Painter>, is_visible: bool) {
    rt.update(|painter, tx| {
        painter.poll(is_visible, None, tx);
    });
}

fn until(rt: &mut Runtime<Painter>, done: impl Fn(&Painter) -> bool) -> TestResult {
    let limit = Instant::now() + WAIT;
    while !done(&rt.state) {
        if let Some(problem) = rt.state.problem() {
            return Err(problem.into());
        }
        if Instant::now() > limit {
            return Err("the page was not painted in time".into());
        }
        poll(rt, true);
        std::thread::sleep(STEP);
    }
    Ok(())
}

#[test]
fn page_diagnostics_do_not_queue_work_for_the_window() {
    let (send, news) = mpsc::channel();
    let hear = listener(Target::default(), send, None);
    let tab = TabId(1);
    hear(Heard::Message(EngineMsg::Console {
        tab,
        text: String::new(),
    }));
    hear(Heard::Message(EngineMsg::Blocked {
        tab,
        what: String::new(),
    }));
    assert!(matches!(news.try_recv(), Err(TryRecvError::Empty)));
}

#[test]
fn nothing_starts_before_there_is_a_page_to_paint() {
    let mut rt = runtime();
    poll(&mut rt, true);
    assert!(matches!(rt.state.power, Power::Off));
}

#[test]
fn an_engine_that_stops_is_told_and_can_be_tried_again() -> TestResult {
    let mut rt = runtime();
    rt.state.show(content(1, "one")?);
    rt.state.hear(News::Stopped);
    assert_eq!(rt.state.problem(), Some(STOPPED));
    rt.state.retry();
    assert_eq!(rt.state.problem(), None);
    Ok(())
}

#[test]
fn the_news_of_a_closed_page_are_ignored() -> TestResult {
    let mut painter = Painter::default();
    painter.show(content(1, "one")?);
    let old = TabId(painter.last_tab);
    let previous = Arc::clone(&painter.stage);
    painter.show(content(2, "two")?);
    assert!(!Arc::ptr_eq(&previous, &painter.stage));
    assert!(!painter.hear(News::Painted(old)));
    assert!(!painter.is_painted());
    assert!(painter.hear(News::Painted(TabId(painter.last_tab))));
    assert!(painter.is_painted());
    Ok(())
}

#[test]
#[ignore = "needs a built engine named by KRAD_ARTIFACT_ENGINE"]
fn the_real_engine_paints_each_version_and_rests_when_hidden() -> TestResult {
    let mut rt = runtime();
    rt.state.place(VIEWPORT);
    rt.state.show(content(1, "<h1>one</h1>")?);
    until(&mut rt, Painter::is_painted)?;
    rt.state.show(content(2, "<h1>two</h1>")?);
    assert!(!rt.state.is_painted());
    until(&mut rt, Painter::is_painted)?;
    poll(&mut rt, false);
    assert!(rt
        .state
        .page
        .as_ref()
        .is_some_and(|page| page.sight == Sight::Hidden));
    rt.state.unused_since = Instant::now().checked_sub(UNUSED_LIMIT);
    poll(&mut rt, false);
    assert!(matches!(rt.state.power, Power::Off));
    until(&mut rt, Painter::is_painted)?;
    Ok(())
}
