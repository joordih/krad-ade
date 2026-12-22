"""Check workspace controls against equivalent keyboard and palette actions on macOS."""

import json
import tempfile
from pathlib import Path

from editor_shortcuts import ROOT, capture, compare, key, palette, tap


def usage_routes(out):
    expected = None
    for name, route in [
        ("toolbar", [tap(2, "Usage")]),
        ("menu", [tap(2, "Change view"), tap(3, "view-Usage")]),
        ("palette", palette(2, "Usage")),
    ]:
        image = capture(out, f"usage-{name}", route)
        with (image.parent / "trace.jsonl").open() as stream:
            mounted = {item["nm"].split("/")[-1] for line in stream
                       for item in json.loads(line).get("m", []) if "/usage-panel/" in item.get("nm", "")}
        missing = {"Limits", "Tokens", "Cost", "usage-environment", "usage-provider",
                   "usage-report", "Close usage"} - mounted
        if missing:
            raise RuntimeError(f"Missing Usage controls from {name}: {sorted(missing)}")
        if expected is not None:
            compare(expected, image)
        expected = image


def main():
    out = Path(tempfile.mkdtemp(prefix="rune-workspace-", dir=ROOT / "target"))
    print(out, flush=True)
    def workspace(name, events):
        clear_caret = dict(t=1, type="click", x=500, y=100)
        return capture(out, name, [clear_caret, *events])

    initial = workspace("initial", [])
    for name, title, button, shortcut in [
        ("settings", "Settings", "Open settings", key(2, ",", cmd=True)),
        ("sidebar", "Toggle sidebar", "Toggle sidebar", key(2, "s", cmd=True, ctrl=True)),
        ("attention", "Attention inbox", "Attention", key(2, "a", cmd=True, shift=True)),
    ]:
        expected = workspace(name, [tap(2, button)])
        compare(initial, expected, identical=False)
        compare(expected, workspace(f"{name}-key", [shortcut]))
        compare(expected, workspace(f"{name}-palette", palette(2, title)))
        if name == "settings":
            menu = [tap(2, "Change view"), tap(3, "view-Settings")]
            compare(expected, workspace("settings-menu", menu))
    usage_routes(out)
    print("Workspace routes produced matching windows.")


if __name__ == "__main__":
    main()
