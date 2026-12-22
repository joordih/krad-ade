"""Regenerate the private Zirconite icons with the shared icon generator."""

from pathlib import Path
import sys

CHANNEL = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(CHANNEL.parents[1] / "icon"))

from generate_icons import CHANNELS, package

if __name__ == "__main__":
    CHANNELS["zirconite"] = ("#ff58aa", "#15151a")
    package("zirconite", CHANNEL)
