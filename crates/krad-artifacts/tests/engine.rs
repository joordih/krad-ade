#![cfg(target_os = "macos")]

use krad_artifacts::wire::{EngineMsg, HostMsg, Layer, TabId, Viewport};
use krad_artifacts::{served_file, Engine, Heard};
use krad_domain::{ArtifactFileMap, ArtifactFiles};
use std::error::Error;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

type TestResult = Result<(), Box<dyn Error>>;

const PROGRAM: &str = "KRAD_ARTIFACT_ENGINE";
const WAIT: Duration = Duration::from_secs(30);
const TAB: TabId = TabId(1);
const VIEWPORT: Viewport = Viewport {
    width: 400.0,
    height: 300.0,
    scale: 2.0,
};
const PAGE: &str = r#"<!doctype html><h1>Hi</h1><script src="probe.js"></script>"#;
const PROBE: &str = r#"
const tried = async (name, attempt) => {
  try { await attempt(); console.log(`probe ${name} OPEN`); }
  catch { console.log(`probe ${name} closed`); }
};
(async () => {
  await tried("internet", () => fetch("https://example.com/"));
  await tried("loopback", () => fetch("http://127.0.0.1:1/"));
  await tried("files", () => fetch("file:///etc/hosts"));
  await tried("another artifact", () => fetch("krad-artifact://other/index.html"));
  await tried("microphone", () => navigator.mediaDevices.getUserMedia({ audio: true }));
  await tried("own file", async () => { if (!(await fetch("missing.js")).ok) throw 0; });
  console.log("probe end");
  location.href = "https://example.com/";
})();
"#;
const PROBES: usize = 6;

fn files() -> Result<ArtifactFiles, Box<dyn Error>> {
    Ok(ArtifactFileMap::from([
        ("index.html".parse()?, PAGE.to_owned()),
        ("probe.js".parse()?, PROBE.to_owned()),
    ])
    .try_into()?)
}

struct Seen {
    probes: Vec<String>,
    painted: bool,
    navigation_blocked: bool,
}

fn watch(engine: &Engine, heard: &Receiver<Heard>) -> Result<Seen, Box<dyn Error>> {
    let files = files()?;
    let mut seen = Seen {
        probes: Vec::new(),
        painted: false,
        navigation_blocked: false,
    };
    let limit = Instant::now() + WAIT;
    while !(seen.painted && seen.navigation_blocked) {
        match heard.recv_timeout(limit.saturating_duration_since(Instant::now()))? {
            Heard::Message(EngineMsg::Fetch { request, path, .. }) => {
                engine.send(HostMsg::File {
                    request,
                    file: served_file(&files, &path),
                })?;
            }
            Heard::Message(EngineMsg::Console { text, .. }) => seen.probes.push(text),
            Heard::Message(EngineMsg::Blocked { what, .. }) => {
                seen.navigation_blocked |= what.starts_with("navigation https://example.com");
            }
            Heard::Message(EngineMsg::Failed { reason, .. }) => return Err(reason.into()),
            Heard::Frame(frame) => seen.painted |= frame.tab == TAB && frame.layer == Layer::Page,
            Heard::Stopped => return Err("the engine stopped".into()),
            Heard::Message(_) => {}
        }
    }
    Ok(seen)
}

#[test]
#[ignore = "needs a built engine named by KRAD_ARTIFACT_ENGINE"]
fn a_page_is_painted_and_cannot_leave_its_artifact() -> TestResult {
    let program = PathBuf::from(std::env::var_os(PROGRAM).ok_or("no engine named")?);
    for _ in 0..2 {
        let (hear, heard) = mpsc::channel();
        let engine = Engine::start(&program, move |news| {
            drop(hear.send(news));
        })?;
        engine.send(HostMsg::Open {
            tab: TAB,
            viewport: VIEWPORT,
            entry: "index.html".to_owned(),
        })?;
        let seen = watch(&engine, &heard)?;
        let closed: Vec<&String> = seen
            .probes
            .iter()
            .filter(|probe| probe.ends_with("closed"))
            .collect();
        assert_eq!(closed.len(), PROBES, "{:?}", seen.probes);
        assert!(!seen.probes.iter().any(|probe| probe.ends_with("OPEN")));
        drop(engine);
        let limit = Instant::now() + WAIT;
        while !matches!(
            heard.recv_timeout(limit.saturating_duration_since(Instant::now()))?,
            Heard::Stopped
        ) {}
    }
    Ok(())
}
