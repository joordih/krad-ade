import argparse
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time

from measure_changes import setup


def build(folder):
    source = Path(__file__).resolve().parent / "macos"
    if Path("target/release").is_dir():
        subprocess.run(["cp", "-cR", "target/release", folder / "release"], check=True)
    obj = folder / "Panel.o"
    subprocess.run(["clang", "-O2", "-Wall", "-fobjc-arc", "-c", source / "Panel.m",
                    "-o", obj], check=True)
    subprocess.run(["cargo", "rustc", "--release", "--offline", "--target-dir", folder,
                    "-p", "krad-rune", "--bin", "krad-rune", "--", "-C", f"link-arg={obj}",
                    "-C", "link-arg=-framework", "-C", "link-arg=QuartzCore"], check=True)
    subprocess.run(["swiftc", "-parse-as-library", "-O", source / "Frames.swift",
                    "-o", folder / "Frames"], check=True)


def metrics(values):
    gaps = sorted((b - a) * 1000 for a, b in zip(values, values[1:]))
    if not gaps or gaps[0] <= 0:
        raise ValueError("Incomplete or unordered timestamps")
    return dict(count=len(values), duration_s=round(values[-1] - values[0], 3),
                median_ms=round(statistics.median(gaps), 2),
                p95_ms=round(gaps[math.ceil(.95 * len(gaps)) - 1], 2),
                worst_ms=round(gaps[-1], 2))


def measure(folder):
    log = (folder / "native.log").read_text().splitlines()
    wheel = [float(line.split()[1]) for line in log if line.startswith("wheel ")]
    samples = (folder / "frames").read_text().splitlines()
    frames = [(float(t), h) for t, h in (line.split() for line in samples)]
    if len(wheel) != 120 or not frames or frames[0][0] > wheel[0] or frames[-1][0] < wheel[-1]:
        raise ValueError(f"Capture missed the scroll in {folder}")
    changes = [t for (_, prev), (t, h) in zip(frames, frames[1:])
               if h != prev and wheel[0] <= t <= wheel[-1] + .3]
    if len(changes) < 2 or changes[-1] - changes[0] < 1.5:
        raise ValueError(f"No sustained change in the code area in {folder}")
    return dict(input=metrics(wheel), updates=metrics(changes))


def capture(binary_dir, folder, env):
    folder.mkdir()
    with (folder / "native.log").open("w") as log, subprocess.Popen(
        [binary_dir / "release/krad-rune"], env=env, stdout=log, stderr=subprocess.STDOUT
    ) as app:
        try:
            time.sleep(2.8)
            if app.poll() is not None:
                raise RuntimeError(f"Rune exited early, see {folder}")
            with (folder / "frames").open("w") as frames:
                subprocess.run([binary_dir / "Frames", str(app.pid)], stdout=frames,
                               check=True, timeout=12)
        finally:
            app.terminate()
            try:
                app.wait(timeout=3)
            except subprocess.TimeoutExpired:
                app.kill()
                raise
    return measure(folder)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()
    if sys.platform != "darwin" or args.runs < 1:
        parser.error("Requires macOS and a positive run count")
    root = Path("target/rune-changes-perf")
    root.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(dir=root, prefix="mac-")).resolve()
    print(folder, flush=True)
    results = []
    with tempfile.TemporaryDirectory(dir=root) as build_dir, tempfile.TemporaryDirectory() as tmp:
        binary_dir = Path(build_dir).resolve()
        build(binary_dir)
        profiles = {}
        for count in (1, 7077):
            home = Path(tmp) / str(count)
            home.mkdir()
            env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
            env.update(HOME=str(home), XDG_CONFIG_HOME=str(home), GIT_CONFIG_NOSYSTEM="1",
                       RUNE_CHANGES_BENCH="1")
            setup(home, env, count)
            profiles[count] = env
        for run in range(args.runs):
            for count in sorted(profiles, reverse=bool(run % 2)):
                sample = capture(binary_dir, folder / f"{count}-{run}", profiles[count])
                print(count, sample, flush=True)
                results.append(dict(files=count, run=run, **sample))
                (folder / "results.json").write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    main()
