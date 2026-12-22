"""Open an isolated workspace in the native GPUI, Rune and GPUI windows on macOS."""

import argparse
import copy
import difflib
import json
import math
import plistlib
import shutil
from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
GPUI = Path("/Applications/Krad ADE.app/Contents/MacOS/krad-ade")
RUNE = ROOT / "target/debug/krad-rune"


def write(path, data):
    path.write_text(json.dumps(data))


def environment(home):
    return dict(HOME=str(home), XDG_CONFIG_HOME=str(home), SHELL="/bin/sh",
               PATH="/usr/bin:/bin:/usr/sbin:/sbin", GIT_CONFIG_NOSYSTEM="1",
               GIT_TERMINAL_PROMPT="0", TMPDIR=str(home))


def fixture(home, split):
    profile = home / "krad-ade"
    profile.mkdir()
    repo = home / "Sample"
    vault = repo / "docs/notes"
    vault.mkdir(parents=True)
    (vault / "guide.md").write_text("# Original guide\n")
    (vault / "other.md").write_text("# Other\n[[Guide]]\n")
    subprocess.run(["git", "init", "-q", str(repo)], env=environment(home), check=True)
    group = dict(id=1, name="Sample", root=str(repo))
    nodes = [dict(id=i, group=1, title=title, kind="Chat", harness="ClaudeCode", state="Idle")
             for i, title in enumerate(["First", "Second", "Third"], 1)]
    sessions = []
    for i, ids in enumerate([[1, 2], [3]], 1):
        tiles = [dict(id=k, share=1 / len(ids)) for k in ids]
        tab = dict(id=1, name="main", arrangement="Columns", tiles=tiles, main_ratio=0.6)
        sessions.append(dict(id=i, group=1, name=f"Session {i}",
                             tabs=dict(tabs=[tab], active=1, next_tab=2)))
    if split:
        panes = [dict(id=i, tabs=[i + 1], shown=i + 1) for i in range(2)]
        divider = dict(divider=1, axis="row", ratio=0.58, first=dict(pane=0), second=dict(pane=1))
        sessions[0]["panes"] = dict(panes=panes, root=dict(split=divider), next_id=2)
    env = dict(name="Demo", nodes=nodes, meta={}, next_id=4, groups=[group],
               sessions=sessions, active_session=1)
    write(profile / "state.json", dict(version=13, environments=[env]))
    side = dict(open=True, width=318, split=0.65, section="explorer", history_height=208)
    view = dict(name="Demo", view="Sessions", focus=1, side_panel=side)
    write(profile / "view.json", dict(version=13, active="Demo", sidebar_width=256,
                                     environments=[view]))
    settings = dict(appearance="Dark", window_material="Opaque", app_updates="Manual",
                    default_harness="ClaudeCode", harness_commands={"ClaudeCode": "/usr/bin/false"},
                    gateway=dict(models=["example", "second"]))
    write(profile / "settings.json", settings)
    return profile, vault


def script(path, split, arrange):
    events = []

    def tap(t, key):
        events.append(dict(t=t, type="tap", key=key))

    def replace(t, text):
        events.append(dict(t=t, type="key", name="a", cmd=True))
        events.append(dict(t=t + 0.2, type="type", text=text, every=0.025))

    tap(1, "rail-session-0-0")
    if split:
        tap(1.35, "focus-chat-2")
        tap(1.7, "focus-chat-1")
    tap(2, "session-overflow")
    tap(3, "session-menu-rename")
    replace(3.5, "Renamed in Rune")
    events.append(dict(t=4.5, type="key", name="Enter"))
    tap(6, "Change view")
    tap(6.6, "view-Notes")
    tap(8, "Edit")
    tap(9, "source-docs/notes/guide.md")
    replace(9.5, "# Revised guide")
    tap(10.5, "Save")
    tap(12, "Open settings")
    tap(13, "Gateway")
    tap(14, "gateway-limit-example")
    replace(14.5, "128000")
    tap(15.5, "settings-apply")
    if arrange:
        for event in events[1:]:
            event["t"] += 4
        events[1:1] = [
            dict(t=1.5, type="secondary-click", key="pane-1"),
            dict(t=2, type="tap", key="Split right"),
            dict(t=3, type="drag", key="chat-divider-2", dx=90, dy=0, dur=0.4),
            dict(t=4, type="tap", key="focus-chat-2"),
            dict(t=5, type="tap", key="focus-chat-1"),
        ]
    write(path, dict(events=events))


def require_desktop():
    source = """
import AppKit
let session = CGSessionCopyCurrentDictionary() as? [String:Any]
print(session?["CGSSessionScreenIsLocked"] as? Bool ?? false)
"""
    if subprocess.check_output(["swift", "-e", source], text=True).strip() == "true":
        raise RuntimeError("macOS is locked. Native input and window captures require an unlocked desktop.")


def window(pid):
    source = f"""
import AppKit
let windows = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as? [[String:Any]]
if let main = windows?.first(where: {{
    $0["kCGWindowOwnerPID"] as? Int == {pid} && $0["kCGWindowLayer"] as? Int == 0 &&
    (($0["kCGWindowBounds"] as? [String:Double])?["Width"] ?? 0) > 400
}}), let id = main["kCGWindowNumber"] as? Int {{ print(id) }}
"""
    return subprocess.check_output(["swift", "-e", source], text=True).strip()


def launch(args, home, out, name):
    require_desktop()
    log = out / f"{name}.log"
    with log.open("w") as stream:
        app = subprocess.Popen(args, env=environment(home), stdout=stream, stderr=subprocess.STDOUT)
        try:
            deadline = time.monotonic() + 60
            while app.poll() is None and time.monotonic() < deadline:
                if name == "rune" and "rune-script-error" in log.read_text():
                    raise RuntimeError(f"Rune script failed. See {log}")
                if name == "rune" and "rune-script-done" not in log.read_text():
                    time.sleep(0.1)
                    continue
                wid = window(app.pid)
                if wid.isdecimal():
                    if name == "rune" and Path(args[0]).resolve().parents[2].suffix == ".app":
                        info = plistlib.loads((Path(args[0]).resolve().parents[1] / "Info.plist").read_bytes())
                        identity = subprocess.check_output([
                            "swift", "-e", "import AppKit; " +
                            f'print(NSRunningApplication(processIdentifier:{app.pid})?.bundleIdentifier ?? "")'
                        ], text=True).strip()
                        if not identity or identity != info["CFBundleIdentifier"]:
                            raise RuntimeError(f"Unexpected running app identity {identity!r}")
                        print(f"Running bundle {identity}", flush=True)
                    time.sleep(1.5)
                    require_desktop()
                    subprocess.run(["screencapture", "-x", "-o", "-l", wid,
                                    str(out / f"{name}.png")], check=True)
                    break
            else:
                raise RuntimeError(f"No {name} window or unfinished script. See {log}")
        finally:
            if app.poll() is None:
                subprocess.run(["swift", "-e", "import AppKit; " +
                                f"_ = NSRunningApplication(processIdentifier:{app.pid})?.terminate()"])
                try:
                    app.wait(timeout=12)
                except subprocess.TimeoutExpired:
                    app.terminate()
                    app.wait(timeout=5)
                    raise
    if app.returncode or "missing key" in log.read_text().lower():
        raise RuntimeError(f"{name} exited with {app.returncode}. See {log}")


def snapshot(profile, vault, out, name):
    data = {part: json.loads((profile / f"{part}.json").read_text())
            for part in ("state", "settings", "view")}
    data["notes"] = {p.name: p.read_bytes().decode("utf-8") for p in vault.glob("*.md")}
    write(out / f"{name}.json", data)
    return data


def check_seed(seed, actual, path="profile"):
    if isinstance(seed, dict) and isinstance(actual, dict):
        for key, value in seed.items():
            check_seed(value, actual.get(key), f"{path}.{key}")
    elif isinstance(seed, list) and isinstance(actual, list) and len(seed) == len(actual):
        for index, value in enumerate(seed):
            check_seed(value, actual[index], f"{path}[{index}]")
    elif isinstance(seed, float) and isinstance(actual, (float, int)):
        if not math.isclose(seed, actual, rel_tol=1e-6):
            raise ValueError(f"{path} changed from {seed} to {actual}")
    elif seed != actual:
        raise ValueError(f"{path} changed from {seed} to {actual}")


def verify(seed, before, rune, after, arrange=False):
    check_seed(seed, before)
    expected = copy.deepcopy(before)
    expected["state"]["environments"][0]["sessions"][0]["name"] = "Renamed in Rune"
    if arrange:
        session = expected["state"]["environments"][0]["sessions"][0]
        ratio = rune["state"]["environments"][0]["sessions"][0]["panes"]["root"]["split"]["ratio"]
        if not 0.57 < ratio < 0.59:
            raise ValueError(f"Unexpected divider position {ratio}")
        session["panes"] = dict(
            panes=[dict(id=0, tabs=[1], shown=1), dict(id=1, tabs=[2], shown=2)],
            root=dict(split=dict(divider=2, axis="row", ratio=ratio, first=dict(pane=0), second=dict(pane=1))),
            next_id=3,
        )
    expected["settings"]["gateway"]["context_windows"] = {"example": 128000}
    expected["notes"]["guide.md"] = "# Revised guide"
    for stage, actual in (("Rune", rune), ("GPUI", after)):
        if actual != expected:
            lines = [json.dumps(data, sort_keys=True, indent=2).splitlines(keepends=True)
                     for data in (expected, actual)]
            raise ValueError("".join(difflib.unified_diff(*lines, fromfile="expected", tofile=stage)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gpui", type=Path, default=GPUI)
    parser.add_argument("--rune", type=Path, default=RUNE)
    parser.add_argument("--out", type=Path, required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--split", action="store_true")
    mode.add_argument("--arrange", action="store_true")
    options = parser.parse_args()
    out = options.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    actions = out / "actions.json"
    script(actions, options.split, options.arrange)
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp).resolve()
        profile, vault = fixture(home, options.split)
        seed = snapshot(profile, vault, out, "seed")
        stages = {}
        for stage in ("before", "rune", "after"):
            args = [options.gpui] if stage != "rune" else [
                options.rune, "--window-script", actions, "--native", "--size", "1400x900",
                "--duration", "32", "--trace", out / "trace.jsonl"]
            launch(args, home, out, stage)
            stages[stage] = snapshot(profile, vault, out, stage)
            original = home / "original"
            if stage == "before":
                profile.rename(original)
                shutil.copytree(original, profile)
            elif stage == "rune" and (profile / "view.json").read_bytes() != (original / "view.json").read_bytes():
                raise ValueError("Rune rewrote view.json")
            print(stage, flush=True)
        verify(seed, **stages, arrange=options.arrange)
        print("Profile round trip passed")


if __name__ == "__main__":
    main()
