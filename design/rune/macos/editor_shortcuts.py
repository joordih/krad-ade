"""Exercise Rune's macOS editor shortcuts in isolated Opaque windows."""

import json
import subprocess
import tempfile
from pathlib import Path

from profile_roundtrip import ROOT, RUNE, fixture, launch, write

SOURCE = """use std::sync::Arc;
use tokio::sync::mpsc;

const CAPACITY: usize = 256;

pub struct EventBus {
    tx: mpsc::Sender<Event>,
}
"""


def key(t, name, **mods):
    return dict(t=t, type="key", name=name, **mods)


def type_text(t, text):
    return dict(t=t, type="type", text=text, every=0.025)


def tap(t, target):
    return dict(t=t, type="tap", key=target)


def palette(t, title):
    return [key(t, "k", cmd=True), type_text(t + 0.2, title), key(t + 0.8, "Enter")]


def capture(output, name, events, *, setup=None, verify=None, source=SOURCE, rune=RUNE):
    out = output / name
    out.mkdir()
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp).resolve()
        profile, _ = fixture(home, False)
        settings = profile / "settings.json"
        write(settings, dict(json.loads(settings.read_text()), arcade="hidden"))
        project = home / "Sample"
        (project / "bus.rs").write_text(source)
        (project / "rs").write_text("Wrong file if the query was cleared.")
        if setup:
            setup(profile)
        path = out / "actions.json"
        last = max((event["t"] for event in events), default=0)
        write(path, dict(events=[*events, dict(t=max(6, last + 0.4), type="move", x=5, y=5)]))
        launch([rune, "--window-script", path, "--native", "--size", "1400x900",
                "--duration", "15", "--trace", out / "trace.jsonl"], home, out, "rune")
        if verify:
            verify(profile)
        if (project / "bus.rs").read_text() != source:
            raise RuntimeError(f"{name} changed the file")
    return out / "rune.png"


def compare(left, right, *, identical=True, below=0):
    subprocess.run(["node", "-e", """
const fs = require("node:fs")
const { PNG } = require("pngjs")
const [a, b] = process.argv.slice(1, 3).map(file => PNG.sync.read(fs.readFileSync(file)))
if (a.width !== b.width || a.height !== b.height) throw new Error("Different capture sizes")
const px = points => Math.round(points * a.width / 1400)
// Only the three system traffic lights vary with macOS window activation.
for (const image of [a, b]) {
  for (let y = px(13); y < px(31); y++) {
    image.data.fill(0, (y * a.width + px(10)) * 4, (y * a.width + px(74)) * 4)
  }
}
const offset = px(Number(process.argv[4])) * a.width * 4
if (offset >= a.data.length) throw new Error("Empty comparison")
if (a.data.subarray(offset).equals(b.data.subarray(offset)) !== (process.argv[3] === "same")) {
  throw new Error("Expected " + process.argv[3] + " pixels in " + process.argv.slice(1, 3).join(", "))
}
""", left, right, "same" if identical else "different", str(below)],
                   cwd=ROOT / "target/rune-parity", check=True)


def main():
    out = Path(tempfile.mkdtemp(prefix="rune-shortcuts-", dir=ROOT / "target"))
    print(out, flush=True)
    search = [type_text(3, "CAPACITY"), key(3.7, "Enter"), tap(4.8, "editor-match-0"),
              tap(5.5, "editor-tab-0")]
    direct = capture(out, "search-key", [key(1.5, "f", cmd=True, shift=True), *search])
    palette = capture(out, "search-palette", [
        key(1.5, "k", cmd=True), type_text(1.85, "Find in files"), key(2.6, "Enter"), *search])
    compare(direct, palette)
    quick = [key(1.5, "o", cmd=True, shift=True), type_text(2, "bus.")]
    finish = [type_text(3, "rs"), key(3.8, "Enter"), tap(4.8, "editor-tab-0")]
    once = capture(out, "quick-open", [*quick, *finish])
    twice = capture(out, "quick-repeat", [*quick, key(2.7, "o", cmd=True, shift=True), *finish])
    compare(once, twice)
    print("Both editor shortcut pairs produced identical windows.")


if __name__ == "__main__":
    main()
