#!/usr/bin/env python3
import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ICONS = ROOT / "assets" / "icons"
APP_ICON = ROOT / "ios" / "Krad" / "AppIcon.icon"
CATALOG = ROOT / "ios" / "Krad" / "Assets.xcassets"
INFO = {"author": "xcode", "version": 1}
BLADE = (
    "M240 16C328 16 402 78 402 155C402 206 373 252 340 270C326 278 314 273 311 255"
    "C300 179 249 140 171 132C144 129 130 115 130 91C130 49 181 16 240 16Z"
)
BLADE_TURNS = (0, 120, 240)
CENTER_X = 240
CENTER_Y = 261
CANVAS = 1024
MARK_SCALE = 1.36
MARK_COLOR = "#ff58aa"
ICON_FILL = "srgb:0.08235,0.08235,0.10196,1.00000"
SKIPPED = {"kraddie", "brand-antigravity-color"}


def write(path: Path, contents: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps({**contents, "info": INFO}, indent=2, sort_keys=True) + "\n")


def sync_icon(source: Path) -> None:
    folder = CATALOG / "Icons" / f"{source.stem}.imageset"
    write(
        folder / "Contents.json",
        {
            "images": [{"filename": source.name, "idiom": "universal"}],
            "properties": {"preserves-vector-representation": True, "template-rendering-intent": "template"},
        },
    )
    (folder / source.name).write_text(source.read_text().replace("currentColor", "#000000"))


def sync_app_icon() -> None:
    blades = "".join(
        f'<path transform="rotate({turn} {CENTER_X} {CENTER_Y})" d="{BLADE}"/>' for turn in BLADE_TURNS
    )
    mark = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{CANVAS}" height="{CANVAS}" viewBox="0 0 {CANVAS} {CANVAS}">'
        f'<g fill="{MARK_COLOR}" transform="translate({CANVAS / 2} {CANVAS / 2}) scale({MARK_SCALE}) '
        f'translate(-{CENTER_X} -{CENTER_Y})">{blades}</g></svg>\n'
    )
    assets = APP_ICON / "Assets"
    assets.mkdir(parents=True, exist_ok=True)
    (assets / "mark.svg").write_text(mark)
    contents = {
        "fill": {"solid": ICON_FILL},
        "groups": [
            {
                "layers": [{"image-name": "mark.svg", "name": "mark"}],
                "shadow": {"kind": "layer-color", "opacity": 0.5},
                "translucency": {"enabled": True, "value": 0.35},
            }
        ],
        "supported-platforms": {"squares": ["iOS"]},
    }
    (APP_ICON / "icon.json").write_text(json.dumps(contents, indent=2) + "\n")


def main() -> None:
    if CATALOG.exists():
        shutil.rmtree(CATALOG)
    write(CATALOG / "Contents.json", {})
    write(CATALOG / "Icons" / "Contents.json", {})
    for source in sorted(ICONS.glob("*.svg")):
        if source.stem not in SKIPPED:
            sync_icon(source)
    sync_app_icon()


main()
