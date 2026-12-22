"""Check the inbox shortcut across restarts without opening Settings."""

import argparse
import json
from pathlib import Path
import tempfile

from editor_shortcuts import compare, key, tap
from profile_roundtrip import ROOT, RUNE, fixture, launch, write


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rune", type=Path, default=RUNE)
    binary = parser.parse_args().rune
    out = Path(tempfile.mkdtemp(prefix="rune-quiet-", dir=ROOT / "target"))
    print(out, flush=True)
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp).resolve()
        profile, _ = fixture(home, False)
        path = profile / "settings.json"
        initial = json.loads(path.read_text())
        hours = dict(switch="off", start="23:15", end="06:45")
        write(path, dict(initial, arcade="hidden", attention=dict(quiet_hours=hours)))
        for stage, click, enabled in [("enabled", True, True), ("reopened", False, True),
                                      ("disabled", True, False)]:
            folder = out / stage
            folder.mkdir()
            actions = folder / "actions.json"
            events = [tap(1, "rail-session-0-0"), key(2, "a", cmd=True, shift=True)]
            if click:
                events.append(tap(3, "Quiet hours"))
            events.append(dict(t=5, type="move", x=5, y=5))
            write(actions, dict(events=events))
            launch([binary, "--window-script", actions, "--native", "--size", "1400x900",
                    "--duration", "15", "--trace", folder / "trace.jsonl"], home, folder, "rune")
            saved = json.loads(path.read_text())
            expected = dict(hours, switch="on" if enabled else "off")
            if saved["attention"]["quiet_hours"] != expected:
                raise RuntimeError(f"{stage} did not preserve the requested schedule")
            if saved["gateway"]["models"] != initial["gateway"]["models"]:
                raise RuntimeError("The inbox changed the gateway models")
    compare(out / "enabled/rune.png", out / "reopened/rune.png")
    compare(out / "reopened/rune.png", out / "disabled/rune.png", identical=False)
    print("Quiet hours persisted across restart and retained the custom schedule.")


if __name__ == "__main__":
    main()
