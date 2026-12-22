import argparse
import json
import math
import os
import re
import statistics
import subprocess
import tempfile
from pathlib import Path


def setup(base, env, files):
    repo = base / "repo"
    repo.mkdir()
    profile = base / "krad-ade"
    profile.mkdir()

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, env=env)

    def write(kind):
        (repo / "a.rs").write_text("".join(f"fn {kind}_{i}() {{}}\n" for i in range(10000)))

    git("init", "-q")
    write("before")
    git("add", "a.rs")
    git("-c", "user.email=test@example.invalid", "-c", "user.name=Test", "commit", "-qm", "initial")
    write("after")
    for i in range(files - 1):
        path = repo / f"src{i // 100}" / f"file{i}.rs"
        path.parent.mkdir(exist_ok=True)
        path.write_text("fn main() {}\n")
    if len(git("status", "--porcelain", "-uall").splitlines()) != files:
        raise ValueError("Unexpected Git status")
    if git("diff", "--numstat").split() != [b"10000", b"10000", b"a.rs"]:
        raise ValueError("Unexpected diff")
    node = dict(id=1, group=1, title="Performance", state="Idle", kind="Chat", harness="Gateway")
    group = dict(id=1, name="perf", root=str(repo))
    demo = dict(name="demo", nodes=[node], meta={}, next_id=2, groups=[group])
    (profile / "state.json").write_text(json.dumps(dict(version=13, environments=[demo])))


def capture(binary, output, env):
    events = [dict(t=1, type="tap", key="rail-session-0-0"),
              dict(t=2, type="tap", key="Show side panel")]
    events.extend(dict(t=4+i/60, type="wheel", x=1250, y=450, dy=-30, precise=True)
                  for i in range(120))
    actions = output / "actions.json"
    actions.write_text(json.dumps(dict(events=events)))
    trace = output / "trace.jsonl"
    log = output / "window.log"
    command = [binary, "--window-script", actions, "--native", "--trace", trace, "--duration", "7"]
    with log.open("w") as stream, subprocess.Popen(
        command, env=env, stdout=stream, stderr=subprocess.STDOUT
    ) as process:
        try:
            process.wait(timeout=9)
        except subprocess.TimeoutExpired:
            process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                raise
        else:
            process.check_returncode()
    messages = log.read_text()
    if "rune-script-window" not in messages and not trace.exists():
        raise ValueError(f"No Rune script or trace detected. Use a debug build or an "
                         f"instrumented binary supporting --window-script. See {log}")
    if "rune-script-done" not in messages:
        raise ValueError(f"Window script did not finish, see {log}")
    return analyze(trace)


def analyze(trace):
    with trace.open() as stream:
        header = json.loads(next(stream))
        frames = [json.loads(line) for line in stream]

    def presented(index):
        return next(f["present_ms"] for f in frames[index:] if f.get("present_ms"))

    press = next(i for i, f in enumerate(frames)
                 if any(e.startswith("press ") and e.endswith("/Show side panel")
                        for e in f.get("ev", [])))
    mounts = {"file": {}, "line": {}}
    for i, frame in enumerate(frames):
        for mount in frame.get("m", []):
            name = mount.get("nm", "")
            match = re.search(r"/session-diff-(file|line)-(\d+)$", name)
            if match:
                kind, index = match.groups()
                if kind == "line" and "/session-diff-body-a.rs/" not in name:
                    raise ValueError("Unexpected file opened")
                mounts[kind].setdefault(int(index), i)

    wheels = [sum(e.startswith("wheel ") for e in f.get("ev", [])) for f in frames]
    active = [i for i, count in enumerate(wheels) if count]
    if sum(wheels) != 120 or max(mounts["line"], default=0) < 150:
        raise ValueError("Scroll incomplete, check window size and wheel coordinates")
    if not press <= mounts["file"][0] <= mounts["line"][0] < active[0]:
        raise ValueError("Panel opened too early or diff missed the scroll")
    if len(mounts["file"]) > 200 or len(mounts["line"]) > 500:
        raise ValueError("Too many rows mounted")
    scroll = frames[active[0]:active[-1]+1]
    times = [f["present_ms"] for f in scroll if f.get("present_ms")]
    gaps = [b-a for a, b in zip(times, times[1:])]
    cpu = [f["quality"]["cpu_ms"] for f in scroll]
    if not gaps or min(gaps) <= 0:
        raise ValueError("Insufficient or unordered presentation timestamps")
    return dict(
        display=[header[k] for k in ("width", "height", "hz", "scale")],
        list_ms=presented(mounts["file"][0])-presented(press),
        diff_ms=presented(mounts["line"][0])-presented(press),
        files_mounted=len(mounts["file"]), lines_mounted=len(mounts["line"]),
        submissions=len(scroll), presentations=len(times), max_wheels=max(wheels),
        cpu_ms=statistics.median(cpu), frame_ms=statistics.median(gaps),
        frame_p95_ms=sorted(gaps)[math.ceil(len(gaps)*0.95)-1],
    )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/krad-rune"))
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    root = Path("target/rune-changes-perf")
    root.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(dir=root)).resolve()
    print(folder, flush=True)
    results = {}
    for count in (1, 7077):
        samples = []
        with tempfile.TemporaryDirectory() as home:
            env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
            env.update(HOME=home, XDG_CONFIG_HOME=home, GIT_CONFIG_NOSYSTEM="1")
            setup(Path(home), env, count)
            for run in range(args.runs):
                output = folder / f"{count}-{run}"
                output.mkdir()
                sample = capture(args.binary.resolve(), output, env)
                samples.append(sample)
                print(count, sample, flush=True)
        medians = {k: statistics.median(s[k] for s in samples)
                   for k in samples[0] if k != "display"}
        results[count] = dict(samples=samples, medians=medians)
        (folder / "results.json").write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    main()

