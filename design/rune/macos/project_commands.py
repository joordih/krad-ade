"""Verify local project and archive commands in isolated macOS windows."""

import json
import tempfile
from pathlib import Path

from editor_shortcuts import ROOT, RUNE, fixture, key, launch, palette, tap, type_text, write


def check_trace(folder):
    required = {
        "existing-tree": {"workspace-folder-path", "folder-error"},
        "create-tree": {"workspace-folder-path", "Create worktree", "new-chat-draft"},
        "dirty-tree": {"remove-project-dialog", "remove-project-error"},
        "remove-tree": {"remove-project-dialog"},
        "add": {"workspace-folder-path"},
        "duplicate": {"workspace-folder-path", "folder-error"},
        "archive": {"archive-confirm"},
        "restore": {"Search archive", "archived-0"},
        "cancel": {"remove-project-dialog"},
        "remove": {"remove-project-dialog"},
    }
    with (folder / "trace.jsonl").open() as stream:
        mounted = {item["nm"].split("/")[-1] for line in stream
                   for item in json.loads(line).get("m", []) if "nm" in item}
    missing = required[folder.name] - mounted
    if missing:
        raise RuntimeError(f"Missing controls in {folder}: {sorted(missing)}")


def run(home, folder, events):
    folder.mkdir()
    script = folder / "actions.json"
    write(script, dict(events=[*events, dict(t=events[-1]["t"] + 2, type="move", x=5, y=5)]))
    launch([RUNE, "--window-script", script, "--native", "--size", "1400x900",
            "--duration", "20", "--trace", folder / "trace.jsonl"], home, folder, "rune")
    check_trace(folder)
    state = json.loads((home / "krad-ade/state.json").read_text())
    return state["environments"][0]


def route(title, menu):
    if menu:
        return [tap(1.5, "Workspaces"), tap(2.3, title)]
    return palette(1.5, title.rstrip("…"))


def check_sessions(env):
    chats = sorted((n["id"], n["title"], n.get("resume"), n["group"]) for n in env["nodes"])
    if chats != [(1, "First", "resume-1", 1), (2, "Second", "resume-2", 1), (3, "Third", None, 1)]:
        raise RuntimeError("Chat identity or project changed")
    sessions = sorted((s["name"], s["group"], sorted(tile["id"] for tab in s["tabs"]["tabs"]
                                                     for tile in tab["tiles"]))
                      for s in env["sessions"])
    if sessions != [("Session 1", 1, [1, 2]), ("Session 2", 1, [3])] or env.get("archive", {}).get("sessions"):
        raise RuntimeError("Session tabs or archive changed")


def exercise(out, menu):
    out.mkdir()
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp).resolve()
        profile, _ = fixture(home, False)
        settings = profile / "settings.json"
        write(settings, dict(json.loads(settings.read_text()), arcade="hidden"))
        path = profile / "state.json"
        state = json.loads(path.read_text())
        for node in state["environments"][0]["nodes"][:2]:
            node["resume"] = f"resume-{node['id']}"
        write(path, state)
        project = home / "Other"
        project.mkdir()
        marker = project / "keep.txt"
        marker.write_text("unchanged")
        add = [*route("Add project", menu), type_text(2.9, str(project)), tap(5.5, "Open folder")]
        added = run(home, out / "add", add)
        check_sessions(added)
        if [g["root"] for g in added["groups"]] != [str(home / "Sample"), str(project)]:
            raise RuntimeError("Project not added to Demo")
        duplicate = run(home, out / "duplicate", [*add, tap(6.5, "Cancel")])
        if added["groups"] != duplicate["groups"]:
            raise RuntimeError("Duplicate folder accepted")
        archived = run(home, out / "archive", [
            tap(1, "rail-session-0-0"), tap(1.6, "session-overflow"),
            tap(2.2, "session-menu-archive"), tap(3, "archive-confirm")])
        saved, = archived["archive"]["sessions"]
        if (saved["name"], saved["group"]) != ("Session 1", 1) or [
                (c["terminal"], c["resume"]) for c in saved["chats"]
        ] != [(1, "resume-1"), (2, "resume-2")]:
            raise RuntimeError("Incorrect archive contents")
        if [n["id"] for n in archived["nodes"]] != [3] or len(archived["sessions"]) != 1:
            raise RuntimeError("Archiving affected another session")
        restored = run(home, out / "restore", [
            tap(1, "rail-session-0-0"), *route("Open project archive", menu),
            type_text(3, "Session 1"), tap(4, "archived-0")])
        check_sessions(restored)
        cancel = run(home, out / "cancel", [
            tap(1, "project-1"), *route("Remove project…", menu), key(3, "Escape")])
        if cancel["groups"] != added["groups"]:
            raise RuntimeError("Cancel removed a project")
        removed = run(home, out / "remove", [
            tap(1, "project-1"), *route("Remove project…", menu), tap(3, "Remove project")])
        check_sessions(removed)
        if removed["groups"] != added["groups"][:1] or marker.read_text() != "unchanged":
            raise RuntimeError("Removal changed the wrong project or its files")
        print(f"{out.name} passed", flush=True)


def main():
    out = Path(tempfile.mkdtemp(prefix="rune-projects-", dir=ROOT / "target"))
    print(out, flush=True)
    exercise(out / "menu", True)
    exercise(out / "palette", False)


if __name__ == "__main__":
    main()
