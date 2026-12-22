"""Check clangd, the chat draft and unsaved editor state in a native Opaque window."""

import json
import tempfile
from pathlib import Path

from editor_shortcuts import key, tap, type_text
from profile_roundtrip import ROOT, RUNE, fixture, launch, write

SOURCE = "int main() {\n  return 0 }\n"
EVENTS = [
    tap(1, "rail-session-0-0"),
    key(1.6, "o", cmd=True, shift=True),
    type_text(2, "sample.cpp"),
    key(2.7, "Enter"),
    tap(6, "editor-ask-1"),
    tap(6.7, "editor-util-problems"),
    tap(7.5, "editor-problem-fix-0"),
    tap(9, "editor-quick-fix-0"),
    tap(10, "editor-util-activity"),
    tap(10.6, "editor-util-terminal"),
    key(11.2, "e", cmd=True),
    key(12, "e", cmd=True),
    dict(t=14, type="move", x=5, y=5),
]


def check_route(trace):
    with trace.open() as stream:
        frames = (json.loads(line) for line in stream)
        for expected in ["editor-ask-1", "editor-problem-fix-0", "editor-quick-fix-0",
                         "source-sample.cpp", "editor-util-body-activity",
                         "editor-util-body-terminal", "session-overflow", "source-sample.cpp"]:
            if not any(item.get("nm", "").endswith("/" + expected)
                       for frame in frames for item in frame.get("m", [])):
                raise RuntimeError(f"Missing {expected} in {trace}")


def main():
    out = Path(tempfile.mkdtemp(prefix="rune-clang-", dir=ROOT / "target"))
    print(out, flush=True)
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp).resolve()
        fixture(home, False)
        source = home / "Sample/sample.cpp"
        source.write_text(SOURCE)
        script = out / "actions.json"
        trace = out / "trace.jsonl"
        write(script, dict(events=EVENTS))
        launch([RUNE, "--window-script", script, "--native", "--size", "1400x900",
                "--duration", "24", "--trace", trace], home, out, "rune")
        if source.read_text() != SOURCE:
            raise RuntimeError("Applying a quick fix changed the source on disk")
        check_route(trace)


if __name__ == "__main__":
    main()
