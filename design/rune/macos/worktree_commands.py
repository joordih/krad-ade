"""Exercise Rune worktree commands with an isolated origin and a dirty checkout."""

import json
import subprocess
import tempfile
from pathlib import Path

from profile_roundtrip import ROOT, environment, fixture, write
from editor_shortcuts import tap, type_text
from project_commands import route, run


def git(repo, *args):
    return subprocess.check_output(
        ["git", "-c", "user.name=Rune", "-c", "user.email=rune@example.invalid", *args],
        cwd=repo, env=environment(repo.parent), text=True).strip()


def seed(home):
    profile, _ = fixture(home, False)
    settings = profile / "settings.json"
    options = dict(folder=dict(custom=str(home / "trees")), branch_prefix="rune/",
                   fetch="fetch_first", base="default_branch", env_files="copy")
    write(settings, dict(json.loads(settings.read_text()), arcade="hidden", worktrees=options))
    base = home / "Sample"
    git(base, "branch", "-M", "main")
    (base / ".gitignore").write_text(".env.local\n")
    git(base, "add", ".")
    git(base, "commit", "-qm", "base")
    origin = home / "origin"
    git(base, "clone", "-q", "--local", str(base), str(origin))
    git(base, "remote", "add", "origin", str(origin))
    git(base, "fetch", "-q", "origin")
    git(base, "remote", "set-head", "origin", "main")
    (origin / "remote.txt").write_text("new revision")
    git(origin, "add", "remote.txt")
    git(origin, "commit", "-qm", "advance origin")
    (base / ".env.local").write_text("SAMPLE=example\n")
    return base, git(origin, "rev-parse", "HEAD")


def exercise(out, menu):
    out.mkdir()
    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp).resolve()
        base, newest = seed(home)
        original = git(base, "rev-parse", "HEAD")
        tree = home / "trees/Sample/topic"
        git(base, "branch", "rune/existing")
        failed = run(home, out / "existing-tree", [
            *route("New worktree…", menu), type_text(3, "existing"), tap(3.8, "Create worktree")])
        if len(failed["groups"]) != 1 or (tree.parent / "existing").exists():
            raise RuntimeError("Branch collision created a project")
        create = [*route("New worktree…", menu), type_text(3, "topic"),
                  tap(3.8, "Create worktree"), type_text(5.5, "Draft in topic")]
        opened = run(home, out / "create-tree", create)
        source, created = opened["groups"]
        if source["root"] != str(base) or created["root"] != str(tree) or created["worktree"] != {
            "branch": "rune/topic", "repo_root": str(base)
        }:
            raise RuntimeError("Incorrect checkout metadata")
        if git(tree, "branch", "--show-current") != "rune/topic" or git(tree, "rev-parse", "HEAD") != newest:
            raise RuntimeError("Branch prefix or fetch not applied")
        env = tree / ".env.local"
        if env.read_bytes() != (base / ".env.local").read_bytes() or env.stat().st_mode & 0o077:
            raise RuntimeError("Environment copy or permissions differ")
        remove = [tap(1, "project-1"), *route("Remove worktree…", menu), tap(3, "Remove worktree")]
        path = home / "krad-ade/state.json"
        state = json.loads(path.read_text())
        workspace = state["environments"][0]
        workspace["sessions"][1]["group"] = created["id"]
        workspace["nodes"][2]["group"] = created["id"]
        write(path, state)
        draft = tree / "remote.txt"
        draft.write_text("pending edit")
        refused = run(home, out / "dirty-tree", remove)
        if refused["groups"] != opened["groups"] or draft.read_text() != "pending edit":
            raise RuntimeError("Git refusal lost project or edits")
        if refused["sessions"] != workspace["sessions"] or refused["nodes"] != workspace["nodes"]:
            raise RuntimeError("Git refusal changed a chat")
        git(tree, "add", "remote.txt")
        git(tree, "commit", "-qm", "saved edit")
        saved = git(tree, "rev-parse", "HEAD")
        removed = run(home, out / "remove-tree", remove)
        if tree.exists() or removed["groups"] != opened["groups"][:1]:
            raise RuntimeError("Worktree not removed")
        if [n["id"] for n in removed["nodes"]] != [1, 2] or [s["id"] for s in removed["sessions"]] != [1]:
            raise RuntimeError("Wrong sessions after removal")
        if git(base, "rev-parse", "rune/topic") != saved or git(base, "rev-parse", "HEAD") != original:
            raise RuntimeError("Lost branch or changed base")
        print(f"{out.name} passed", flush=True)


def main():
    out = Path(tempfile.mkdtemp(prefix="rune-worktrees-", dir=ROOT / "target"))
    print(out, flush=True)
    exercise(out / "menu", True)
    exercise(out / "palette", False)


if __name__ == "__main__":
    main()
