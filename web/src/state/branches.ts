import type { Branch } from "../protocol/Branch";
import type { Worktree } from "../protocol/Worktree";

export const LOCAL_BRANCHES = "Branches";
export const REMOTE_BRANCHES = "Remote branches";
export const SEARCH_BRANCHES = "Search branches or create a worktree…";
export const OPEN_AS_WORKTREE = "Open as worktree";
export const CREATE_WORKTREE = "Create worktree";

export type BranchSection = { title: string; branches: Branch[] };

export function branchLabel(branch: Branch): string {
  if (branch.place.place === "remote" && !branch.name.startsWith(`${branch.place.remote}/`)) {
    return `${branch.place.remote}/${branch.name}`;
  }
  return branch.name;
}

export function branchSections(branches: readonly Branch[], worktrees: readonly Worktree[]): BranchSection[] {
  const checkedOut = new Set(
    worktrees.flatMap((worktree) => (worktree.branch === null ? [] : [worktree.branch])),
  );
  const tracked = new Set(
    branches.flatMap((branch) =>
      branch.place.place === "local" && branch.upstream ? [branch.upstream] : [],
    ),
  );
  const local = branches.filter(
    (branch) => branch.place.place === "local" && !checkedOut.has(branch.name),
  );
  const remote = branches.filter(
    (branch) => branch.place.place === "remote" && !tracked.has(branchLabel(branch)),
  );
  return [
    { title: LOCAL_BRANCHES, branches: local },
    { title: REMOTE_BRANCHES, branches: remote },
  ].filter((section) => section.branches.length > 0);
}

export function searchBranches(
  branches: readonly Branch[],
  worktrees: readonly Worktree[],
  query: string,
): BranchSection[] {
  const needle = query.trim().toLocaleLowerCase();
  const sections = branchSections(branches, worktrees);
  if (!needle) return sections;
  return sections
    .map((section) => ({
      ...section,
      branches: section.branches.filter(
        (branch) =>
          branchLabel(branch).toLocaleLowerCase().includes(needle) ||
          (branch.upstream?.toLocaleLowerCase().includes(needle) ?? false),
      ),
    }))
    .filter((section) => section.branches.length > 0);
}

export function worktreeName(query: string): string {
  return query.trim();
}
