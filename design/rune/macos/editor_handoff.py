"""Verify editor handoff in an isolated native window with two recorded CLIs."""

import json
from pathlib import Path
import shutil
import tempfile

from editor_shortcuts import ROOT, capture, key, tap, type_text
from profile_roundtrip import write


def setup(profile):
    fixtures = ROOT / "crates/krad-chat/tests/fixtures/fake-harness"
    home = profile.parent
    for name in ("claude-turn.jsonl", "codex-turn.jsonl", "codex-thread.json"):
        shutil.copyfile(fixtures / name, home / name)
    commands = {}
    for agent, name in (("ClaudeCode", "claude"), ("Codex", "codex")):
        executable = home / name
        loop = "while IFS= read -r line; do"
        executable.write_text((fixtures / name).read_text().replace(
            loop, loop + """\n    printf '%s\\n' "$line" >> "$0.input" """))
        executable.chmod(0o700)
        commands[agent] = str(executable)
    settings = profile / "settings.json"
    write(settings, dict(json.loads(settings.read_text()), harness_commands=commands))


def verify(profile, submitted):
    env = json.loads((profile / "state.json").read_text())["environments"][0]
    chats = {node["id"]: node["harness"] for node in env["nodes"] if node.get("kind") == "Chat"}
    expected = "Codex" if submitted else "ClaudeCode"
    if chats != {1: expected, 2: "ClaudeCode", 3: "ClaudeCode"} or env["active_session"] != 1:
        raise RuntimeError(f"Unexpected conversation change: {chats}")
    original = (profile.parent / "claude.input").read_text()
    if original.count("first question") != 1 or "second question" in original:
        raise RuntimeError("Unexpected Claude input")
    wire = profile.parent / "codex.input"
    calls = [json.loads(line) for line in wire.read_text().splitlines()] if wire.exists() else []
    turns = [call["params"] for call in calls if call.get("method") == "turn/start"]
    if len(turns) != int(submitted):
        raise RuntimeError(f"Unexpected number of Codex turns: {len(turns)}")
    if submitted:
        prompt = turns[0]["input"][0]["text"]
        parts = ["first question", "Two tabs rotate at once.", "second question"]
        if any(prompt.count(part) != 1 for part in parts) or not prompt.endswith(parts[-1]):
            raise RuntimeError("Missing or repeated handoff text")
    print(f"{expected} retained chat 1, {len(turns)} Codex turns", flush=True)


def main():
    out = Path(tempfile.mkdtemp(prefix="rune-handoff-", dir=ROOT / "target"))
    print(out, flush=True)
    draft = [tap(1, "rail-session-0-0"), key(1.4, "e", cmd=True),
             tap(2.4, "chat-draft"), type_text(2.6, "first question"), key(3.2, "Enter"),
             tap(4.5, "chat-harness"), tap(5.2, "start-harness-1"),
             tap(5.7, "new-chat-draft"), type_text(6, "second question")]
    capture(out, "draft", draft, setup=setup, verify=lambda p: verify(p, False))
    cancel = [*draft, tap(6.9, "Cancel handoff")]
    capture(out, "cancel", cancel, setup=setup, verify=lambda p: verify(p, False))
    capture(out, "submit", [*cancel, tap(7.5, "chat-harness"), tap(8, "start-harness-1"),
                            tap(8.7, "Send")], setup=setup, verify=lambda p: verify(p, True))


if __name__ == "__main__":
    main()
