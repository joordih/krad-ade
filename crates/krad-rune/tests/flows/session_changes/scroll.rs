use super::*;
use std::io::Write as _;
use std::time::Instant;

const FRAMES: usize = 120;

#[test]
#[ignore = "timing sample, run in isolation with --release --ignored --nocapture"]
fn measure_changes_scroll() -> Result<(), Box<dyn std::error::Error>> {
    let patch = sample_patch();
    for count in [1, FILE_COUNT, FILE_COUNT, 1, 1, FILE_COUNT] {
        let mut rt = panel(count, patch.clone());
        rt.frame(0.);
        rt.settle_all();
        let (x, y) = rt.find("session-diff-line-4").ok_or("missing line")?;
        let mut built = ENTRIES
            .take()
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        HIGHLIGHTS.with_borrow_mut(Vec::clear);
        let mut times = Vec::with_capacity(FRAMES);
        let mut builds = Vec::new();
        for frame in 0..FRAMES {
            let start = Instant::now();
            rt.wheel(x, y, -30.);
            rt.frame(1. / 60.);
            times.push(start.elapsed());
            let entries = ENTRIES.take();
            if !entries.is_empty() {
                builds.push((frame, entries.len()));
                for index in entries {
                    assert!(built.insert(index), "file {index} rebuilt at frame {frame}");
                }
            }
        }
        let highlighted = HIGHLIGHTS.with_borrow(Vec::len);
        assert!(rt.find("session-diff-line-0").is_none());
        assert!(rt.find("session-diff-line-170").is_some());
        assert!(highlighted > 0 && highlighted < 500);
        times.sort_unstable();
        writeln!(
            std::io::stdout().lock(),
            "files={count} p50={:?} p95={:?} max={:?} rows={} builds={builds:?} highlighted={highlighted}",
            times[FRAMES / 2 - 1],
            times[FRAMES * 95 / 100 - 1],
            times[FRAMES - 1],
            built.len()
        )?;
    }
    Ok(())
}

fn sample_patch() -> FilePatch {
    let n = LONG_DIFF_LINES / 2;
    let mut patch =
        format!("diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,{n} +1,{n} @@\n");
    for (sign, name) in [('-', "before"), ('+', "after")] {
        for i in 0..n {
            let _ = writeln!(patch, "{sign}fn {name}_{i}() {{}}");
        }
    }
    parse_patch(&patch).remove(0)
}

fn panel(count: usize, patch: FilePatch) -> Runtime<State> {
    let mut state = State::default();
    let mut files = metadata(count);
    for (i, file) in files.iter_mut().skip(1).enumerate() {
        file.path = PathBuf::from(format!("src{}/file{i}.rs", i / 100));
        file.status = PatchStatus::Added;
    }
    files[0].path = patch.path.clone();
    let model = &mut state.home.detail.changes;
    model.set_patches(Ok(files));
    model.set_detail(Path::new("a.rs"), Ok(patch));
    Runtime::new(
        state,
        |s: &State, _| view(&s.home.detail.changes, None, &[], 600.),
        (600., 800.),
        Env::new(true, 2.),
    )
}
