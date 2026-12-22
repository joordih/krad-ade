"""Cross-check command evidence against the catalog and a Rune test run."""

import argparse
import csv
import re
import subprocess
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CATALOG = ROOT / "crates/krad-ui/src/app_commands.rs"


def command_ids():
    source = CATALOG.read_text(encoding="utf-8")
    array = re.search(r"const APP_COMMANDS:\s*\[AppCommand;\s*(\d+)]\s*=\s*\[(.*?)\n];", source, re.S)
    if not array:
        raise ValueError("Cannot locate APP_COMMANDS")
    ids = re.findall(r'^\s*command\(\s*"([^"]+)"', array[2], re.M)
    if len(set(ids)) != int(array[1]):
        raise ValueError("Check APP_COMMANDS for duplicate IDs or unsupported syntax")
    return set(ids)


def verify(log):
    with (HERE / "commands.csv").open(newline="", encoding="utf-8") as file:
        rows = list(csv.DictReader(file))
    catalog = command_ids()
    registered = Counter(row["command_id"] for row in rows)
    views = set(re.findall(r"^\| (V\d+) ·", (HERE / "views.md").read_text(encoding="utf-8"), re.M))
    passed = Counter(re.findall(r"^test (?:\w+::)*(\w+) \.\.\. ok$", log, re.M))
    errors = []
    if "test result: FAILED" in log or "test result: ok." not in log:
        errors.append("Rune test run failed or did not finish")
    for key in sorted(catalog | registered.keys()):
        if key not in catalog or registered[key] != 1:
            errors.append(f"{key} must occur once in the catalog and commands.csv")
    for row in rows:
        if row["view_id"] not in views:
            errors.append(f"{row['command_id']} has unknown view {row['view_id']}")
        if passed[row["rune_test"]] != 1:
            errors.append(f"{row['command_id']} needs one passing test named {row['rune_test']}")
    if errors:
        raise SystemExit("\n".join(errors))
    print(f"{len(rows)} command IDs match. All referenced Rune tests passed.")
    for view in sorted(views - {row["view_id"] for row in rows}):
        print(f"{view} has no command rows. Check view interactions separately.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--log", type=Path, help="Output of one cargo test -p krad-rune run")
    args = parser.parse_args()
    if args.log:
        verify(args.log.read_text(encoding="utf-8"))
    else:
        run = subprocess.run(
            ["cargo", "test", "-p", "krad-rune", "--color", "never"],
            cwd=ROOT, text=True, stdout=subprocess.PIPE,
        )
        if run.returncode:
            print(run.stdout)
            raise SystemExit(run.returncode)
        verify(run.stdout)
