import { describe, expect, it } from "vitest";
import type { GitRead } from "../protocol/GitRead";
import type { GroupGit } from "../protocol/GroupGit";
import { branchCaption, changedPath, changeFolder, changeForPath, changeMark, changeMarks, changeMenuLabel, changeSections, changeTone, groupGit, hasRemote, historyRevisions, NO_CHANGE_MARKS, shownLines, stagedChange, totalLines, unstagedChange, withGitRead } from "./git";

function read(root: string, remotes: boolean[]): GitRead {
  return {
    host: { kind: "local" },
    root,
    git: {
      repo_root: root,
      status: {} as never,
      lines: {},
      worktrees: [],
      refs: { branches: remotes.map((remote, at) => ({ name: `b${at}`, place: remote ? { place: "remote", remote: "origin" } : { place: "local" }, upstream: null, is_head: at === 0 })), tags: [] },
    },
  };
}

describe("git reads", () => {
  it("keeps the latest read of each root and sees its remote branches", () => {
    const reads = withGitRead(withGitRead([], read("/r", [false])), read("/r", [false, true]));
    expect(reads).toHaveLength(1);
    expect(hasRemote(reads, { kind: "local" }, "/r")).toBe(true);
    expect(hasRemote(reads, { kind: "local" }, "/other")).toBe(false);
    expect(hasRemote([read("/r", [false])], { kind: "local" }, "/r")).toBe(false);
  });
});

function changed(): GroupGit {
  const modified = { path: "src/ui/App.tsx", kind: "modified" as const, origin: null };
  const fresh = { path: "notes.md", kind: "untracked" as const, origin: null };
  return {
    repo_root: "/repo/",
    status: { head: null, branch: "main", upstream: null, ahead: 0, behind: 0, changes: [modified, fresh], staged: [modified], unstaged: [fresh] },
    lines: { "src/ui/App.tsx": { added: 3, removed: 1 }, "notes.md": { added: 2, removed: 0 } },
    worktrees: [],
    refs: { branches: [], tags: [] },
  };
}

describe("change marks", () => {
  it("letters and colours each kind of change as the desktop tree does", () => {
    expect(changeMark("modified")).toBe("M");
    expect(changeMark("untracked")).toBe("U");
    expect(changeMark("added")).toBe("A");
    expect(changeMark("deleted")).toBe("D");
    expect(changeMark("renamed")).toBe("R");
    expect(changeMark("conflicted")).toBe("!");
    expect(changeTone("renamed")).toBe("modified");
    expect(changeTone("untracked")).toBe("added");
    expect(changeTone("conflicted")).toBe("removed");
  });

  it("marks changed files by their full path and every folder above them", () => {
    const marks = changeMarks(changed());
    expect(marks.files.get("/repo/src/ui/App.tsx")).toBe("modified");
    expect(marks.files.get("/repo/notes.md")).toBe("untracked");
    expect(marks.folders.has("/repo/src/ui")).toBe(true);
    expect(marks.folders.has("/repo/src")).toBe(true);
    expect(marks.folders.has("/repo")).toBe(true);
    expect(marks.folders.has("/repo/src/ui/App.tsx")).toBe(false);
    expect(changeMarks(undefined)).toBe(NO_CHANGE_MARKS);
  });

  it("marks the files of a Windows folder although git writes its paths with slashes", () => {
    const git = { ...changed(), repo_root: "C:/repo" };
    const marks = changeMarks(git);
    expect(marks.files.get("C:\\repo\\src\\ui\\App.tsx")).toBe("modified");
    expect(marks.folders.has("C:\\repo\\src")).toBe(true);
    expect(changedPath(git, git.status.unstaged[0]!)).toBe("C:\\repo\\notes.md");
  });

  it("finds the group's read, sums its lines and splits staged from unstaged", () => {
    const git = changed();
    const reads: GitRead[] = [{ host: { kind: "local" }, root: "/repo", git }];
    expect(groupGit(reads, { kind: "local" }, "/repo")).toBe(git);
    expect(groupGit(reads, { kind: "local" }, "/else")).toBeUndefined();
    expect(totalLines(git)).toEqual({ added: 5, removed: 1 });
    expect(changeSections(git).map((section) => section.label)).toEqual(["Staged Changes", "Changes"]);
    expect(changedPath(git, git.status.unstaged[0]!)).toBe("/repo/notes.md");
    expect(changeFolder("src/ui/App.tsx")).toBe("src/ui");
    expect(changeFolder("notes.md")).toBe("");
  });

  it("finds a change by path and knows which side it is on", () => {
    const git = changed();
    expect(changeForPath(git, "src/ui/App.tsx")?.kind).toBe("modified");
    expect(stagedChange(git, "src/ui/App.tsx")?.path).toBe("src/ui/App.tsx");
    expect(unstagedChange(git, "notes.md")?.path).toBe("notes.md");
    expect(changeForPath(git, "missing.ts")).toBeUndefined();
    expect(changeMenuLabel({ path: "notes.md", kind: "untracked", origin: null })).toBe("Delete file");
    expect(changeMenuLabel({ path: "a.ts", kind: "modified", origin: null })).toBe("Discard changes");
  });

  it("captions the branch with its ahead and behind counts", () => {
    const git = changed();
    expect(branchCaption(git)).toBe("main");
    expect(branchCaption({ ...git, status: { ...git.status, ahead: 2, behind: 1 } })).toBe("main ↑2 ↓1");
    expect(branchCaption({ ...git, status: { ...git.status, branch: null, head: "abc" } })).toBe("detached");
    expect(branchCaption(undefined)).toBe("");
  });

  it("asks the history for HEAD and its upstream", () => {
    const git = changed();
    expect(historyRevisions(git)).toEqual(["HEAD"]);
    expect(historyRevisions({ ...git, status: { ...git.status, upstream: "origin/main" } })).toEqual([
      "HEAD",
      "origin/main",
    ]);
  });
});

describe("shown line counts", () => {
  it("shows only the counts that are not zero", () => {
    expect(shownLines({ added: 3, removed: 0 })).toEqual({ added: 3, removed: undefined });
    expect(shownLines({ added: 0, removed: 2 })).toEqual({ added: undefined, removed: 2 });
    expect(shownLines({ added: 0, removed: 0 })).toEqual({ added: undefined, removed: undefined });
    expect(shownLines({ added: 1, removed: 1 })).toEqual({ added: 1, removed: 1 });
  });
});
