"""Check tab-local zoom, focus and persisted scale through native Rune actions."""

import json
import math
import tempfile
from pathlib import Path

from editor_shortcuts import ROOT, capture, compare, key, palette, tap, type_text


def scales(profile):
    state = json.loads((profile / "state.json").read_text())
    return {node["id"]: node.get("text_scale", 1.0)
            for node in state["environments"][0]["nodes"]}


def measure(out, name, route, expected, *, reference=False, terminal=False):
    def verify(profile):
        values = scales(profile)
        target = 4 if terminal else 1
        siblings = {1: 1, 2: 1, 3: 1} if terminal else {2: 1, 3: 1}
        if not math.isclose(values.pop(target), expected, rel_tol=1e-6) or values != siblings:
            raise RuntimeError(f"Unexpected tab scales in {name}: {scales(profile)}")

        if terminal and (profile.parent / "Sample/check").read_text() != "ok\n":
            raise RuntimeError(f"Shell did not receive the command in {name}")

    if terminal:
        events = [tap(1, "rail-session-0-0"), key(1.4, "e", cmd=True),
                  tap(2.4, "terminal-command"), *route, type_text(4.3, "echo ok > check"),
                  key(5, "Enter")]
        return capture(out, name, events, verify=verify)

    events = [tap(1, "rail-session-0-0"), tap(1.5, "chat-draft"),
              type_text(1.8, "Pending draft" if reference else "Pending"), *route]
    if not reference:
        events.append(type_text(4.5, " draft"))
    events.append(key(5.2, "Tab"))
    return capture(out, name, events, verify=verify)


def zoom(t, name):
    return key(t, name, cmd=True, alt=True)


def exercise(terminal):
    prefix = "rune-termzoom-" if terminal else "rune-zoom-"
    out = Path(tempfile.mkdtemp(prefix=prefix, dir=ROOT / "target"))
    print(out, flush=True)
    base = measure(out, "base", [], 1, reference=True, terminal=terminal)
    for name, title, symbol, scale in [
        ("larger", "Larger text", "=", 1.1),
        ("smaller", "Smaller text", "-", 1 / 1.1),
        ("reset", "Reset text size", "0", 1),
    ]:
        start = [zoom(2.7, "=")] if name == "reset" else []
        direct = measure(out, name, [*start, zoom(3, symbol)], scale, terminal=terminal)
        chosen = measure(out, name + "-palette", [*start, *palette(3, title)], scale, terminal=terminal)
        compare(direct, chosen)
        if not terminal:
            compare(base, direct, below=710)
        compare(base, direct, identical=name == "reset")


def main():
    exercise(False)
    exercise(True)
    print("Zoom commands preserved chat and terminal input and sibling scales.")


if __name__ == "__main__":
    main()
