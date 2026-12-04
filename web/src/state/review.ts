import type { Approvals } from "../protocol/Approvals";
import type { Change } from "../protocol/Change";
import type { CiStatus } from "../protocol/CiStatus";
import type { CodeHost } from "../protocol/CodeHost";
import type { CodeHostLogin } from "../protocol/CodeHostLogin";
import type { Discussion } from "../protocol/Discussion";
import type { Fetched } from "../protocol/Fetched";
import type { FixOutcome } from "../protocol/FixOutcome";
import type { Job } from "../protocol/Job";
import type { JobId } from "../protocol/JobId";
import type { ListedRequests } from "../protocol/ListedRequests";
import type { LoginState } from "../protocol/LoginState";
import type { MergeRequest } from "../protocol/MergeRequest";
import type { MergeRequestQuery } from "../protocol/MergeRequestQuery";
import type { MergeRequestState } from "../protocol/MergeRequestState";
import type { MergeStatus } from "../protocol/MergeStatus";
import type { Note } from "../protocol/Note";
import type { RequestDetailRead } from "../protocol/RequestDetailRead";
import type { RequestId } from "../protocol/RequestId";
import type { RequestRef } from "../protocol/RequestRef";
import type { ReviewAnswered } from "../protocol/ReviewAnswered";
import type { ReviewConnection } from "../protocol/ReviewConnection";
import type { ReviewScope } from "../protocol/ReviewScope";
import type { RowFacts } from "../protocol/RowFacts";
import type { StateFilter } from "../protocol/StateFilter";
import type { User } from "../protocol/User";

export const REVIEW_FILTERS = ["open", "merged", "mine", "reviewer", "closed"] as const;

export type ReviewFilter = (typeof REVIEW_FILTERS)[number];

export const REVIEW_FILTER_LABEL: Record<ReviewFilter, string> = {
  open: "Open",
  merged: "Merged",
  mine: "Mine",
  reviewer: "Reviewer: me",
  closed: "Closed",
};

export type ReviewSort = "newest" | "oldest";

export type ReviewWords = {
  requests: string;
  loading: string;
  empty: string;
  noneOpen: string;
  noneOpenDetail: string;
  draftPlaceholder: string;
  openWeb: string;
  reload: string;
  diffFrom: string;
  checking: string;
  blocks: string;
  noPipeline: string;
  noPipelines: string;
  signIn: string;
  connecting: string;
  unavailable: string;
  hostLabel: string;
};

const GITLAB_WORDS: ReviewWords = {
  requests: "Merge requests",
  loading: "Loading merge requests…",
  empty: "No merge requests",
  noneOpen: "No merge request open",
  noneOpenDetail: "Pick one in the list to read its changes and review it.",
  draftPlaceholder: "Comment on this merge request…",
  openWeb: "Open in GitLab",
  reload: "Reload from GitLab",
  diffFrom: "from GitLab",
  checking: "GitLab is checking it",
  blocks: "GitLab blocks the merge",
  noPipeline: "No pipeline ran for this merge request.",
  noPipelines: "No pipelines ran for this merge request.",
  signIn: "Sign in to GitLab",
  connecting: "Connecting to GitLab…",
  unavailable: "GitLab is unavailable",
  hostLabel: "GitLab",
};

const GITHUB_WORDS: ReviewWords = {
  requests: "Pull requests",
  loading: "Loading pull requests…",
  empty: "No pull requests",
  noneOpen: "No pull request open",
  noneOpenDetail: "Pick one in the list to read its changes and review it.",
  draftPlaceholder: "Comment on this pull request…",
  openWeb: "Open in GitHub",
  reload: "Reload from GitHub",
  diffFrom: "from GitHub",
  checking: "GitHub is checking it",
  blocks: "GitHub blocks the merge",
  noPipeline: "No Actions run for this pull request.",
  noPipelines: "No Actions runs for this pull request.",
  signIn: "Sign in to GitHub",
  connecting: "Connecting to GitHub…",
  unavailable: "GitHub is unavailable",
  hostLabel: "GitHub",
};

export function reviewWords(host: CodeHost): ReviewWords {
  return host === "Github" ? GITHUB_WORDS : GITLAB_WORDS;
}

export function otherHost(host: CodeHost): CodeHost {
  return host === "Github" ? "Gitlab" : "Github";
}

export type ReviewConnectionState =
  | { state: "idle" }
  | { state: "connecting" }
  | { state: "signed_out"; reason: string }
  | { state: "failed"; message: string }
  | { state: "ready"; host: CodeHost; me: User };

export type ReviewWriteState = { request: RequestId; failure: string | null };

export type ReviewFixState = { request: RequestId; job: JobId; fix: FixOutcome };

export type ReviewState = {
  probed: CodeHost | null | undefined;
  connection: ReviewConnectionState;
  listed: Fetched<ListedRequests> | undefined;
  facts: Record<number, RowFacts>;
  detail: RequestDetailRead | undefined;
  fixing: JobId[];
  lastWrite: ReviewWriteState | undefined;
  lastFix: ReviewFixState | undefined;
};

export const EMPTY_REVIEW: ReviewState = {
  probed: undefined,
  connection: { state: "idle" },
  listed: undefined,
  facts: {},
  detail: undefined,
  fixing: [],
  lastWrite: undefined,
  lastFix: undefined,
};

const KEY_SEPARATOR = "\u001f";

export function reviewKey(environment: string, root: string): string {
  return `${environment}${KEY_SEPARATOR}${root}`;
}

export function reviewConnection(connection: ReviewConnection): ReviewConnectionState {
  switch (connection.connection) {
    case "ready":
      return { state: "ready", host: connection.host, me: connection.me };
    case "signed_out":
      return { state: "signed_out", reason: connection.reason };
    case "failed":
      return { state: "failed", message: connection.message };
  }
}

export function applyReviewAnswer(review: ReviewState, answered: ReviewAnswered): ReviewState {
  const answer = answered.answer;
  switch (answer.answer) {
    case "probed":
      return { ...review, probed: answer.host };
    case "connected":
      return { ...review, connection: reviewConnection(answer.connection) };
    case "listed":
      return { ...review, listed: answer.listed };
    case "facts":
      if (answer.facts.fetched !== "ready") return review;
      return { ...review, facts: { ...review.facts, [answer.iid]: answer.facts.value } };
    case "detail":
      return { ...review, detail: answer.detail };
    case "written":
      return { ...review, lastWrite: { request: answered.request, failure: answer.failure } };
    case "fixed":
      return {
        ...review,
        fixing: review.fixing.filter((known) => known !== answer.job),
        lastFix: { request: answered.request, job: answer.job, fix: answer.fix },
      };
    case "issues":
      return review;
  }
}

export function applyCodeHostLogin(
  logins: Partial<Record<CodeHost, LoginState>>,
  login: CodeHostLogin,
): Partial<Record<CodeHost, LoginState>> {
  return { ...logins, [login.host]: login.state };
}

export function fixStart(review: ReviewState, job: JobId): ReviewState {
  if (review.fixing.includes(job)) return review;
  return { ...review, fixing: [...review.fixing, job] };
}

export function filterQuery(filter: ReviewFilter, meId: number | null): MergeRequestQuery {
  const state = stateFilter(filter);
  const scope = scopeFilter(filter);
  const reviewer = filter === "reviewer" ? meId : null;
  return { state, scope, reviewer };
}

function stateFilter(filter: ReviewFilter): StateFilter {
  switch (filter) {
    case "merged":
      return "Merged";
    case "closed":
      return "Closed";
    case "open":
    case "mine":
    case "reviewer":
      return "Opened";
  }
}

function scopeFilter(filter: ReviewFilter): ReviewScope {
  return filter === "mine" ? "CreatedByMe" : "All";
}

export function filterCountLabel(filter: ReviewFilter, count: number): string {
  return filter === "open" ? `${REVIEW_FILTER_LABEL[filter]} ${count}` : REVIEW_FILTER_LABEL[filter];
}

export function requestTitle(request: MergeRequest): string {
  if (!request.draft) return request.title;
  return request.title.toLowerCase().startsWith("draft:") ? request.title : `Draft: ${request.title}`;
}

export function requestAuthor(request: MergeRequest): string {
  return `@${request.author.username}`;
}

export function requestSigil(host: CodeHost): string {
  return host === "Github" ? "#" : "!";
}

export function requestNumber(host: CodeHost, iid: number): string {
  return `${requestSigil(host)}${iid}`;
}

function searchable(request: MergeRequest): string {
  return [String(request.iid), request.title, request.author.username, request.author.name, request.source_branch, request.target_branch]
    .join(" ")
    .toLowerCase();
}

export function visibleRequests(requests: readonly MergeRequest[], query: string, sort: ReviewSort): MergeRequest[] {
  const needle = query.trim().toLowerCase().replace(/^[@!#]/, "");
  const matched = needle === "" ? [...requests] : requests.filter((request) => searchable(request).includes(needle));
  return sortRequests(matched, sort);
}

export function sortRequests(requests: readonly MergeRequest[], sort: ReviewSort): MergeRequest[] {
  const direction = sort === "newest" ? -1 : 1;
  return [...requests].sort((left, right) => direction * left.created_at.localeCompare(right.created_at));
}

export function requestRef(project: string, request: MergeRequest): RequestRef {
  return { project, iid: request.iid };
}

export function requestStateLabel(state: MergeRequestState): string {
  switch (state) {
    case "Opened":
      return "Open";
    case "Closed":
      return "Closed";
    case "Locked":
      return "Locked";
    case "Merged":
      return "Merged";
    case "Other":
      return "Unknown state";
  }
}

export type StatusTone = "info" | "success" | "error" | "muted";

export function requestStateTone(state: MergeRequestState): StatusTone {
  switch (state) {
    case "Opened":
      return "info";
    case "Merged":
      return "success";
    case "Closed":
      return "error";
    case "Locked":
    case "Other":
      return "muted";
  }
}

export function mergeStatusLabel(status: MergeStatus | null, words: ReviewWords): string {
  switch (status) {
    case "Mergeable":
      return "Ready to merge";
    case "Checking":
    case "Unchecked":
    case null:
      return words.checking;
    case "Conflict":
      return "Has conflicts";
    case "NeedRebase":
      return "Needs a rebase";
    case "NotApproved":
      return "Needs approval";
    case "DiscussionsNotResolved":
      return "Has unresolved threads";
    case "DraftStatus":
      return "Is a draft";
    case "CiMustPass":
      return "Waits for a passing pipeline";
    case "CiStillRunning":
      return "Pipeline still running";
    case "Other":
      return words.blocks;
  }
}

export function approvalTally(approvals: Approvals): { given: number; needed: number } {
  const given = approvals.approved_by.length;
  return { given, needed: Math.max(approvals.approvals_required, given + approvals.approvals_left) };
}

export function approvalsFromFacts(facts: RowFacts | undefined): { given: number; needed: number } | undefined {
  return facts ? approvalTally(facts.approvals) : undefined;
}

export type CiTone = "success" | "error" | "muted" | "disabled";

export type CiMark = { label: string; icon: string; tone: CiTone; spins: boolean };

const CI_LABEL: Record<CiStatus, string> = {
  Created: "Created",
  WaitingForResource: "Waiting for resource",
  Preparing: "Preparing",
  Pending: "Pending",
  Running: "Running",
  Success: "Passed",
  Failed: "Failed",
  Canceling: "Canceling",
  Canceled: "Canceled",
  Skipped: "Skipped",
  Manual: "Manual",
  Scheduled: "Scheduled",
  Other: "Unknown",
};

const RUNNING_CI: readonly CiStatus[] = [
  "Running",
  "Pending",
  "Preparing",
  "WaitingForResource",
  "Created",
  "Canceling",
  "Scheduled",
];

export function isCiRunning(status: CiStatus): boolean {
  return RUNNING_CI.includes(status);
}

export function ciMark(status: CiStatus | null): CiMark {
  if (status === null) return { label: "Unknown", icon: "minus-sign", tone: "disabled", spins: false };
  if (status === "Success") return { label: CI_LABEL[status], icon: "checkmark-circle-02", tone: "success", spins: false };
  if (status === "Failed" || status === "Canceled") {
    return { label: CI_LABEL[status], icon: "cancel-circle", tone: "error", spins: false };
  }
  if (isCiRunning(status)) return { label: CI_LABEL[status], icon: "loading-03", tone: "muted", spins: true };
  return { label: CI_LABEL[status], icon: "minus-sign", tone: "disabled", spins: false };
}

export function pipelineLabel(status: CiStatus | null): string {
  return status === null ? "No pipeline" : `Pipeline ${ciMark(status).label.toLowerCase()}`;
}

export type StageSummary = { name: string; status: CiStatus };

const RUNNING_STAGE: readonly CiStatus[] = [
  "Running",
  "Pending",
  "Preparing",
  "WaitingForResource",
  "Created",
  "Canceling",
];

export function stageStatus(statuses: readonly CiStatus[]): CiStatus {
  if (statuses.includes("Failed")) return "Failed";
  if (statuses.some((status) => RUNNING_STAGE.includes(status))) return "Running";
  if (statuses.every((status) => status === "Manual")) return "Manual";
  if (statuses.every((status) => status === "Skipped")) return "Skipped";
  if (statuses.includes("Canceled")) return "Canceled";
  return "Success";
}

export function stages(jobs: readonly Job[]): StageSummary[] {
  const sorted = [...jobs].sort((left, right) => left.id - right.id);
  const groups: Array<{ name: string; statuses: CiStatus[] }> = [];
  for (const job of sorted) {
    const last = groups[groups.length - 1];
    if (last && last.name === job.stage) last.statuses.push(job.status);
    else groups.push({ name: job.stage, statuses: [job.status] });
  }
  return groups.map((group) => ({ name: group.name, status: stageStatus(group.statuses) }));
}

export function jobsInStage(jobs: readonly Job[], stage: string): Job[] {
  return jobs.filter((job) => job.stage === stage);
}

export function failedJobs(jobs: readonly Job[] | undefined): Job[] {
  return (jobs ?? []).filter((job) => job.status === "Failed");
}

export function runTime(duration: number | null | undefined): string | undefined {
  if (duration === null || duration === undefined) return undefined;
  const seconds = Math.max(0, Math.floor(duration));
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  if (hours > 0) return `${hours}h ${minutes % 60}m`;
  if (minutes > 0) return `${minutes}m ${seconds % 60}s`;
  return `${seconds}s`;
}

const SHORT_TIME_LENGTH = 16;

export function shortTime(iso: string): string {
  return iso.slice(0, SHORT_TIME_LENGTH).replace("T", " ");
}

const FIRST_WORD = 0;
const SECOND_WORD = 1;
const SINGLE_INITIALS = 2;

export function initials(name: string): string {
  const words = name.trim().split(/\s+/).filter(Boolean);
  const first = words[FIRST_WORD];
  if (!first) return "?";
  const second = words[SECOND_WORD];
  if (second) return `${first[0] ?? ""}${second[0] ?? ""}`.toUpperCase();
  return first.slice(0, SINGLE_INITIALS).toUpperCase();
}

export type ThreadPlacement = {
  discussion: Discussion;
  path: string;
  side: "additions" | "deletions";
  lineNumber: number;
};

export function threadPlacement(discussion: Discussion): ThreadPlacement | undefined {
  for (const note of discussion.notes) {
    const position = note.position;
    if (!position) continue;
    const path = position.new_path ?? position.old_path;
    if (!path) continue;
    if (position.new_line !== null) {
      return { discussion, path, side: "additions", lineNumber: position.new_line };
    }
    if (position.old_line !== null) {
      return { discussion, path, side: "deletions", lineNumber: position.old_line };
    }
  }
  return undefined;
}

export function threadsForFile(discussions: readonly Discussion[], path: string): ThreadPlacement[] {
  return discussions
    .map(threadPlacement)
    .filter((placement): placement is ThreadPlacement => placement !== undefined && placement.path === path)
    .sort((left, right) => left.lineNumber - right.lineNumber);
}

export function discussionComments(discussion: Discussion): Note[] {
  return discussion.notes.filter((note) => !note.system);
}

export function threadUnresolved(discussion: Discussion): boolean {
  return discussion.notes.some((note) => note.resolvable && !note.resolved);
}

export function threadResolved(discussion: Discussion): boolean {
  return discussion.notes.some((note) => note.resolvable) && !threadUnresolved(discussion);
}

export function unresolvedThreads(discussions: readonly Discussion[]): Discussion[] {
  return discussions.filter(threadUnresolved);
}

export function threadExcerpt(discussion: Discussion): string {
  const body = discussionComments(discussion)[0]?.body ?? "";
  return body.split("\n")[0] ?? "";
}

const DEV_NULL = "/dev/null";
const OLD_PREFIX = "a/";
const NEW_PREFIX = "b/";
const OLD_HEADER = "--- ";
const NEW_HEADER = "+++ ";
const DIFF_HEADER = "diff --git ";

export function changePatch(change: Change): string {
  if (change.diff.startsWith(DIFF_HEADER) || change.diff.startsWith(OLD_HEADER)) return change.diff;
  const oldPath = change.new_file ? DEV_NULL : `${OLD_PREFIX}${change.old_path}`;
  const newPath = change.deleted_file ? DEV_NULL : `${NEW_PREFIX}${change.new_path}`;
  return `${OLD_HEADER}${oldPath}\n${NEW_HEADER}${newPath}\n${change.diff}`;
}

export function fileBase(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

export function changeCaption(change: Change): string {
  return change.renamed_file ? `${change.old_path} → ${change.new_path}` : change.new_path;
}

export function readyValue<T>(fetched: Fetched<T> | undefined): T | undefined {
  return fetched?.fetched === "ready" ? fetched.value : undefined;
}

export function fetchedFailure<T>(fetched: Fetched<T> | undefined): string | undefined {
  return fetched?.fetched === "failed" ? fetched.value : undefined;
}

export function reviewAllows(permissions: readonly string[]): boolean {
  return permissions.includes("drive");
}

export type ReviewNotice = { level: "info" | "success" | "warning" | "error"; text: string };

export function fixNotice(fix: FixOutcome): ReviewNotice {
  switch (fix.fix) {
    case "sent":
      return { level: "info", text: `Sent the failure to the agent on ${fix.branch}` };
    case "started":
      return { level: "success", text: `Started an agent on ${fix.branch}` };
    case "in_fork":
      return { level: "info", text: `The branch lives in a fork, not in this group's repository; check it out from ${fix.fork ?? "the fork"}` };
    case "no_repository":
      return { level: "warning", text: "The group is not a git repository." };
    case "no_branch":
      return { level: "warning", text: `Fetch the branch first: no local or remote branch is named ${fix.branch}` };
    case "no_chat":
      return { level: "warning", text: "Could not open a chat for the fix." };
    case "failed":
      return { level: "error", text: fix.message };
  }
}
