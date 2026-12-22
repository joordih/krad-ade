"""Verify forward and reverse search in a large file on macOS."""

from pathlib import Path
import tempfile

from editor_history import open_file
from editor_shortcuts import ROOT, capture, compare, key, tap, type_text


def main():
    out = Path(tempfile.mkdtemp(prefix="rune-find-", dir=ROOT / "target"))
    print(out, flush=True)
    source = "".join(f"// line {n} {'Needle' if n in (100, 19900) else 'ordinary'}\n"
                     for n in range(1, 20001))
    search = [*open_file(1, "bus.rs"), tap(2.6, "Find in file"), type_text(3, "Needle")]

    def match(name, events):
        return capture(out, name, [*search, *events], source=source)

    first = match("first", [key(4, "Enter")])
    last = match("last", [key(4, "Enter", shift=True)])
    document_top = 170
    compare(first, last, identical=False, below=document_top)
    compare(last, match("previous", [key(4, "Enter"), tap(5, "Previous match")]),
            below=document_top)
    compare(first, match("next", [key(4, "Enter", shift=True), tap(5, "Next match")]),
            below=document_top)
    print("Both wraparound destinations match keyboard navigation.")


if __name__ == "__main__":
    main()
