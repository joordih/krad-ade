import { describe, expect, it } from "vitest";
import type { Branch } from "../protocol/Branch";
import type { Worktree } from "../protocol/Worktree";
import { branchLabel, branchSections, searchBranches, worktreeName } from "./branches";

const main: Branch = { name: "main", place: { place: "local" }, upstream: "origin/main", is_head: true };
const feature: Branch = { name: "feature", place: { place: "local" }, upstream: null, is_head: false };
const other: Branch = { name: "other", place: { place: "local" }, upstream: "origin/other", is_head: false };
const remoteMain: Branch = {
  name: "origin/main",
  place: { place: "remote", remote: "origin" },
  upstream: null,
  is_head: false,
};
const remoteOther: Branch = {
  name: "origin/other",
  place: { place: "remote", remote: "origin" },
  upstream: null,
  is_head: false,
};
const remoteLoose: Branch = {
  name: "origin/loose",
  place: { place: "remote", remote: "origin" },
  upstream: null,
  is_head: false,
};

const worktrees: Worktree[] = [{ path: "/repo", branch: "main" }];

describe("branch switcher", () => {
  it("labels remote branches with their remote once", () => {
    expect(branchLabel(main)).toBe("main");
    expect(branchLabel(remoteMain)).toBe("origin/main");
    expect(branchLabel({ ...remoteMain, name: "main" })).toBe("origin/main");
  });

  it("leaves out branches checked out in a worktree and remotes a local branch tracks", () => {
    const sections = branchSections([main, feature, other, remoteMain, remoteOther, remoteLoose], worktrees);
    expect(sections.map((section) => section.title)).toEqual(["Branches", "Remote branches"]);
    expect(sections[0]?.branches.map((branch) => branch.name)).toEqual(["feature", "other"]);
    expect(sections[1]?.branches.map(branchLabel)).toEqual(["origin/loose"]);
  });

  it("searches names and upstreams", () => {
    const branches = [main, feature, other, remoteMain, remoteOther, remoteLoose];
    expect(searchBranches(branches, worktrees, "feat").map((section) => section.branches.length)).toEqual([1]);
    expect(
      searchBranches(branches, worktrees, "origin/").map((section) => section.branches.map(branchLabel)),
    ).toEqual([["other"], ["origin/loose"]]);
    expect(searchBranches(branches, worktrees, "")).toHaveLength(2);
  });

  it("names a worktree from the typed query", () => {
    expect(worktreeName("  topic ")).toBe("topic");
  });
});
