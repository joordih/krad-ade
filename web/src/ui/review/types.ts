import type { JobId } from "../../protocol/JobId";
import type { MergeOptions } from "../../protocol/MergeOptions";

export const REVIEW_TABS = ["overview", "commits", "changes", "pipelines"] as const;

export type ReviewTab = (typeof REVIEW_TABS)[number];

export const REVIEW_TAB_LABEL: Record<ReviewTab, string> = {
  overview: "Overview",
  commits: "Commits",
  changes: "Changes",
  pipelines: "Pipelines",
};

export type ReviewActions = {
  comment: (body: string) => void;
  reply: (discussion: string, body: string) => void;
  resolve: (discussion: string) => void;
  lineComment: (path: string, line: number, body: string) => void;
  approve: () => void;
  revoke: () => void;
  merge: (options: MergeOptions) => void;
  fixJob: (job: JobId) => void;
};
