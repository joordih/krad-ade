"""Check the session inspector after switching through files and terminal."""

from pathlib import Path
import tempfile

from editor_handoff import setup
from editor_shortcuts import ROOT, capture, compare, key, tap, type_text


def main():
    out = Path(tempfile.mkdtemp(prefix="rune-side-", dir=ROOT / "target"))
    print(out, flush=True)
    opened = [tap(1, "rail-session-0-0"), tap(1.6, "chat-draft"),
              type_text(1.9, "first question"), key(2.5, "Enter"), tap(3.6, "session-readout")]
    direct = capture(out, "direct", opened, setup=setup)
    switched = capture(out, "switch", [
        *opened, tap(4.5, "Show files changed"), tap(5.2, "Terminal"),
        tap(5.9, "session-readout"), tap(6.7, "Close context"), tap(7.5, "session-readout")
    ], setup=setup)
    for path in (direct, switched):
        for line in path.with_suffix(".log").read_text().splitlines():
            if "unkeyed sibling shift" in line and "/session-side" in line:
                raise RuntimeError(line)
    compare(direct, switched)
    print("The context panel matches after switching through files and terminal.")


if __name__ == "__main__":
    main()
