import type { CommitLabel } from "../protocol/CommitLabel";
import type { HistoryCommit } from "../protocol/HistoryCommit";
import type { SerdeSystemTime } from "../protocol/SerdeSystemTime";

const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const MONTH = 30 * DAY;
const YEAR = 365 * DAY;
const JUST_NOW = "just now";

export function commitAge(time: SerdeSystemTime, nowSeconds = Date.now() / 1000): string {
  const seconds = Math.max(0, nowSeconds - time.secs_since_epoch);
  if (seconds < MINUTE) return JUST_NOW;
  if (seconds < HOUR) return `${Math.floor(seconds / MINUTE)} min ago`;
  if (seconds < DAY) return `${Math.floor(seconds / HOUR)} h ago`;
  if (seconds < MONTH) return `${Math.floor(seconds / DAY)} d ago`;
  if (seconds < YEAR) return `${Math.floor(seconds / MONTH)} mo ago`;
  return `${Math.floor(seconds / YEAR)} y ago`;
}

export function labelName(label: CommitLabel): string {
  if ("branch" in label) return label.branch.name;
  if ("remote" in label) return label.remote;
  return label.tag;
}

export function labelTone(label: CommitLabel): "accent" | "warning" | "info" {
  if ("tag" in label) return "warning";
  if ("remote" in label) return "info";
  return "accent";
}

export function visibleLabels(labels: readonly CommitLabel[]): CommitLabel[] {
  return [...labels];
}

const TOOLTIP_SEPARATOR = " · ";

export function commitTooltip(commit: HistoryCommit, nowSeconds?: number): string {
  const labels = commit.labels.map(labelName).join(", ");
  const head = [commit.sha.slice(0, 8), commit.author, commitAge(commit.time, nowSeconds)];
  if (labels) head.push(labels);
  return `${head.join(TOOLTIP_SEPARATOR)}\n${commit.subject}`;
}
