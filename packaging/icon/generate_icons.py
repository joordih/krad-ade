"""Package Krad icons with Inkscape 1.2+ and Pillow. Run with --help for channel options."""

from __future__ import annotations

import argparse
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from PIL import Image

ICON_DIR = Path(__file__).resolve().parent
ROOT = ICON_DIR.parents[1]
PNG_SIZES = (16, 24, 32, 48, 64, 128, 256, 512, 1024)
ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)
CHANNELS = {
    "stable": ("#292a30", "#faf9f5"),
    "beta": ("#bcff37", "#15151a"),
}
SVG = '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"'
MARK = (ICON_DIR / "krad.svg").read_text(encoding="utf-8").split("</title>")[1].split("</svg>")[0]


def tile(channel: str, small: bool) -> str:
    """Give the taskbar sizes a wider mark and less transparent padding."""
    background, ink = CHANNELS[channel]
    inset, scale = (28, 1.56) if small else (100, 1.31)
    side = 1024 - 2 * inset
    return f'''{SVG} viewBox="0 0 1024 1024">
    <rect x="{inset}" y="{inset}" width="{side}" height="{side}" rx="{side * .225}"
          fill="{background}" stroke="#ffffff" stroke-opacity=".16" stroke-width="4"/>
    <g fill="{ink}" transform="translate(512 512) scale({scale}) translate(-238 -245)">{MARK}</g>
    </svg>'''


def banner(width: int, height: int) -> str:
    """Draw the wordmark and a sequence of offset outlines of the same symbol."""
    lines = []
    for i in range(22):
        color = ("#bcff37", "#ff58aa", "#faf9f5")[i // 8]
        lines.append(f'<use xlink:href="#mark" transform="translate({i*6} {-i*4})" stroke="{color}"/>')
    left = 96 if width == 1280 else 160
    scale = .91 if width == 1280 else .8
    right = width - left - 600 * scale
    return f'''{SVG} viewBox="0 0 {width} {height}">
    <defs>{MARK}</defs>
    <rect width="100%" height="100%" fill="#17181c"/>
    <g transform="translate({left} {height/2-127})" fill="#faf9f5" font-family="Inter, sans-serif">
      <use xlink:href="#mark" transform="translate(0 5) scale(.253)"/>
      <text x="146" y="115" font-weight="700" font-size="152" letter-spacing="-7">krad</text>
      <g font-size="40" letter-spacing="-1.4" fill="#dedee2">
        <text y="209">Many coding agents.</text>
        <text y="259">One native workspace.</text>
      </g>
    </g>
    <g transform="translate({right} {height/2-203*scale}) scale({scale})"
       fill="#17181c" stroke-width="2.6">{''.join(lines)}</g>
    </svg>'''


def export(source: Path, destination: Path, width: int) -> None:
    """Render a vector asset directly at the target resolution."""
    destination.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["inkscape", str(source), "-w", str(width), "-o", str(destination)], check=True)


def package(channel: str, root: Path) -> None:
    """Keep the original file names expected by Cargo, the installer and the app bundle."""
    packaging = root / "packaging"
    png = packaging / "icon" / "png"
    with TemporaryDirectory() as work:
        source = Path(work) / "icon.svg"
        for size in PNG_SIZES:
            source.write_text(tile(channel, size <= 48), encoding="utf-8")
            export(source, png / f"krad-ade-{size}.png", size)
    images = {}
    for size in PNG_SIZES:
        with Image.open(png / f"krad-ade-{size}.png") as image:
            images[size] = image.copy()
    for folder, suffix, sizes in (("windows", "ico", ICO_SIZES), ("macos", "icns", PNG_SIZES)):
        target = packaging / folder / f"krad-ade.{suffix}"
        target.parent.mkdir(parents=True, exist_ok=True)
        images[max(sizes)].save(target, sizes=[(n, n) for n in sizes],
                                 append_images=[images[n] for n in sizes])


def brand() -> None:
    """Update the logo and both GitHub previews independently of the selected build."""
    export(ICON_DIR / "krad.svg", ICON_DIR / "krad-ade-logo.png", 1024)
    assets = ROOT / "assets"
    with TemporaryDirectory() as work:
        source = Path(work) / "banner.svg"
        source.write_text(banner(1600, 520), encoding="utf-8")
        export(source, assets / "banner.png", 1600)
        source.write_text(banner(1280, 640), encoding="utf-8")
        for stem in ("social-preview", "social-preview-readme"):
            export(source, assets / "screenshots" / f"{stem}.png", 1280)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--channel", choices=CHANNELS, default="stable")
    parser.add_argument("--output", type=Path, help="Stage only the selected icons outside the checkout")
    args = parser.parse_args()
    package(args.channel, args.output or ROOT)
    if args.output is None and args.channel == "stable":
        brand()
