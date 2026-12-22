"""Compare editor history through controls, macOS shortcuts and the command palette."""

import tempfile
from pathlib import Path

from editor_shortcuts import ROOT, capture, compare, key, palette, tap, type_text


def open_file(t, name):
    return [key(t, "o", cmd=True, shift=True), type_text(t + 0.3, name), key(t + 0.8, "Enter")]


def main():
    out = Path(tempfile.mkdtemp(prefix="rune-history-", dir=ROOT / "target"))
    print(out, flush=True)
    opened = [*open_file(1, "bus.rs"), *open_file(2.4, "guide.md"), tap(3.7, "editor-tab-1")]
    back = capture(out, "back", [*opened, tap(4, "Navigate back")])
    forward = capture(out, "forward", [*opened, tap(4, "Navigate back"), tap(5, "Navigate forward")])
    # Direct tab selection changes the enabled arrows above the document.
    document_top = 125
    compare(back, forward, identical=False, below=document_top)
    compare(back, capture(out, "first-tab", [*opened, tap(4, "editor-tab-0")]), below=document_top)
    compare(forward, capture(out, "second-tab", opened), below=document_top)
    for route, previous, following in [
        ("keys", [key(4, "-", ctrl=True)], [key(5, "_", ctrl=True, shift=True, base="-")]),
        ("palette", palette(4, "Navigate back"), palette(5, "Navigate forward")),
    ]:
        compare(back, capture(out, f"{route}-back", [*opened, *previous]))
        compare(forward, capture(out, f"{route}-forward", [*opened, *previous, *following]))
    print("Both history destinations matched through all three routes.")


if __name__ == "__main__":
    main()
