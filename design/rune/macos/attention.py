"""Exercise the native inbox and the chat draft with a recorded permission request."""

import argparse
from functools import partial
import json
from pathlib import Path
import shutil
import tempfile

from editor_shortcuts import ROOT, capture, compare, key, tap, type_text
from profile_roundtrip import RUNE, write


def setup(profile):
    fixtures = ROOT / "crates/krad-runtime/tests/fixtures/fake-harness"
    home = profile.parent
    for name in ("claude-ask-request.jsonl", "claude-ask-answer.jsonl"):
        shutil.copyfile(fixtures / name, home / name)
    script = (fixtures / "claude-ask").read_text()
    loop = "while IFS= read -r line; do"
    script = script.replace(loop, loop + """\n    printf '%s\\n' "$line" >> "$0.input" """)
    exe = home / "claude-ask"
    exe.write_text(script.replace('cat "$here/claude-ask-request', 'sleep 2; cat "$here/claude-ask-request'))
    exe.chmod(0o700)
    settings = profile / "settings.json"
    write(settings, dict(json.loads(settings.read_text()), harness_commands={"ClaudeCode": str(exe)}))


def verify(profile, answered):
    wire = (profile.parent / "claude-ask.input").read_text()
    requests = [json.loads(line) for line in wire.splitlines()]
    replies = [item["response"] for item in requests if item["type"] == "control_response"]
    if len(replies) != int(answered) or any(r["request_id"] != "ask-1" for r in replies):
        raise RuntimeError("Unexpected permission response")
    if wire.count("List it") != 1 or "draft only" in wire:
        raise RuntimeError("Unexpected user message")
    if wire.count('"behavior":"allow"') != int(answered):
        raise RuntimeError("Unexpected count of permission responses")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rune", type=Path, default=RUNE)
    record = partial(capture, rune=parser.parse_args().rune, setup=setup)
    out = Path(tempfile.mkdtemp(prefix="rune-attention-", dir=ROOT / "target"))
    print(out, flush=True)
    opened = [tap(1, "rail-session-0-0"), tap(1.6, "chat-draft"),
              type_text(2, "List it"), key(2.5, "Enter"), tap(3, "chat-draft"),
              type_text(3.3, "draft only"), key(5.5, "a", cmd=True, shift=True)]
    filtered = [*opened, tap(6, "inbox-Asks")]
    empty = record(out, "filtered", filtered, verify=lambda p: verify(p, False))
    pending = [*filtered, tap(6.4, "inbox-clear-filter"), tap(6.9, "inbox-Allow")]
    shown = record(out, "pending", pending, verify=lambda p: verify(p, False))
    answered = [*pending, tap(7.4, "notice-Demo-1-Permission-0-Allow once")]
    finished = [*answered, tap(8.6, "inbox-Finished")]
    done = record(out, "finished", finished, verify=lambda p: verify(p, True))
    seen = record(out, "seen", [*finished, tap(9.3, "seen-notice-Demo-1-Finished"),
                                  tap(9.9, "inbox-All")],
                   verify=lambda p: verify(p, True))
    compare(done, seen, identical=False, below=130)
    compare(empty, shown, identical=False, below=130)
    compare(shown, done, identical=False, below=600)
    print("The inbox sent a single permission response and kept the draft private.")


if __name__ == "__main__":
    main()
