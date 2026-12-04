import { describe, expect, it } from "vitest";
import type { Change } from "../protocol/Change";
import type { Discussion } from "../protocol/Discussion";
import type { Job } from "../protocol/Job";
import type { MergeRequest } from "../protocol/MergeRequest";
import type { Note } from "../protocol/Note";
import type { ReviewAnswered } from "../protocol/ReviewAnswered";
import {
  EMPTY_REVIEW,
  applyCodeHostLogin,
  applyReviewAnswer,
  approvalTally,
  approvalsFromFacts,
  changeCaption,
  changePatch,
  ciMark,
  discussionComments,
  fileBase,
  filterCountLabel,
  filterQuery,
  fixNotice,
  fixStart,
  initials,
  mergeStatusLabel,
  pipelineLabel,
  requestStateLabel,
  requestStateTone,
  requestNumber,
  requestSigil,
  requestTitle,
  reviewAllows,
  reviewConnection,
  reviewKey,
  reviewWords,
  runTime,
  shortTime,
  sortRequests,
  stageStatus,
  stages,
  threadExcerpt,
  threadPlacement,
  threadResolved,
  threadUnresolved,
  threadsForFile,
  unresolvedThreads,
  visibleRequests,
} from "./review";

const author = { id: 1, username: "ana", name: "Ana Ruiz" };

function request(overrides: Partial<MergeRequest> = {}): MergeRequest {
  return {
    iid: 7,
    title: "Add review screen",
    description: "A description",
    state: "Opened",
    draft: false,
    author,
    reviewers: [],
    source_branch: "review-screen",
    head_repository: "Same",
    target_branch: "main",
    sha: "abc123",
    detailed_merge_status: "Mergeable",
    has_conflicts: false,
    user_notes_count: 2,
    web_url: "https://example.test/7",
    created_at: "2026-11-20T10:00:00Z",
    updated_at: "2026-11-21T10:00:00Z",
    head_pipeline: null,
    diff_refs: null,
    ...overrides,
  };
}

function note(overrides: Partial<Note> = {}): Note {
  return {
    id: 1,
    body: "Looks good",
    author,
    created_at: "2026-11-20T10:00:00Z",
    system: false,
    resolvable: true,
    resolved: false,
    position: null,
    ...overrides,
  };
}

function discussion(id: string, notes: Note[]): Discussion {
  return { id, individual_note: false, notes };
}

function job(id: number, stage: string, status: Job["status"]): Job {
  return { id, name: `job ${id}`, stage, status, web_url: "https://example.test/job", duration: null };
}

const change: Change = {
  old_path: "src/a.ts",
  new_path: "src/a.ts",
  diff: "@@ -1 +1 @@\n-old\n+new\n",
  new_file: false,
  renamed_file: false,
  deleted_file: false,
};

describe("review filters", () => {
  it("maps each filter to a query", () => {
    expect(filterQuery("open", 9)).toEqual({ state: "Opened", scope: "All", reviewer: null });
    expect(filterQuery("merged", 9)).toEqual({ state: "Merged", scope: "All", reviewer: null });
    expect(filterQuery("mine", 9)).toEqual({ state: "Opened", scope: "CreatedByMe", reviewer: null });
    expect(filterQuery("reviewer", 9)).toEqual({ state: "Opened", scope: "All", reviewer: 9 });
    expect(filterQuery("closed", 9)).toEqual({ state: "Closed", scope: "All", reviewer: null });
  });

  it("counts only the open filter", () => {
    expect(filterCountLabel("open", 4)).toBe("Open 4");
    expect(filterCountLabel("merged", 4)).toBe("Merged");
  });

  it("filters by title, author, branch and iid, then sorts", () => {
    const older = request({ iid: 3, title: "Older", created_at: "2026-11-01T10:00:00Z" });
    const newer = request({ iid: 8, title: "Newer", created_at: "2026-11-20T10:00:00Z" });
    const list = [older, newer];
    expect(visibleRequests(list, "newer", "newest").map((item) => item.iid)).toEqual([8]);
    expect(visibleRequests(list, "@ana", "newest")).toHaveLength(2);
    expect(visibleRequests(list, "review-screen", "newest")).toHaveLength(2);
    expect(visibleRequests(list, "!3", "newest").map((item) => item.iid)).toEqual([3]);
    expect(sortRequests(list, "newest").map((item) => item.iid)).toEqual([8, 3]);
    expect(sortRequests(list, "oldest").map((item) => item.iid)).toEqual([3, 8]);
  });
});

describe("review badges", () => {
  it("labels requests and their state", () => {
    expect(requestTitle(request())).toBe("Add review screen");
    expect(requestTitle(request({ draft: true }))).toBe("Draft: Add review screen");
    expect(requestTitle(request({ draft: true, title: "Draft: ready" }))).toBe("Draft: ready");
    expect(requestStateLabel("Opened")).toBe("Open");
    expect(requestStateLabel("Other")).toBe("Unknown state");
    expect(requestStateTone("Merged")).toBe("success");
    expect(requestStateTone("Closed")).toBe("error");
  });

  it("numbers pull requests with a hash and merge requests with a bang", () => {
    expect(requestSigil("Github")).toBe("#");
    expect(requestSigil("Gitlab")).toBe("!");
    expect(requestNumber("Github", 1)).toBe("#1");
    expect(requestNumber("Gitlab", 1)).toBe("!1");
  });

  it("explains a merge status and tallies approvals", () => {
    const words = reviewWords("Gitlab");
    expect(mergeStatusLabel("Mergeable", words)).toBe("Ready to merge");
    expect(mergeStatusLabel("Checking", words)).toBe("GitLab is checking it");
    expect(mergeStatusLabel("Conflict", words)).toBe("Has conflicts");
    expect(mergeStatusLabel(null, words)).toBe("GitLab is checking it");
    expect(mergeStatusLabel("DiscussionsNotResolved", words)).toBe("Has unresolved threads");
    expect(
      approvalTally({ approved: false, approvals_required: 2, approvals_left: 1, approved_by: [{ user: author }] }),
    ).toEqual({ given: 1, needed: 2 });
    expect(
      approvalTally({ approved: false, approvals_required: 0, approvals_left: 2, approved_by: [{ user: author }] }),
    ).toEqual({ given: 1, needed: 3 });
    expect(approvalsFromFacts(undefined)).toBeUndefined();
  });

  it("marks pipeline statuses with an icon and tone", () => {
    expect(ciMark("Success")).toMatchObject({ icon: "checkmark-circle-02", tone: "success", spins: false });
    expect(ciMark("Failed")).toMatchObject({ icon: "cancel-circle", tone: "error" });
    expect(ciMark("Running")).toMatchObject({ icon: "loading-03", tone: "muted", spins: true });
    expect(ciMark(null)).toMatchObject({ tone: "disabled" });
    expect(pipelineLabel("Success")).toBe("Pipeline passed");
    expect(pipelineLabel(null)).toBe("No pipeline");
  });

  it("folds job statuses per stage in first-appearance order", () => {
    const jobs = [
      job(1, "build", "Success"),
      job(2, "test", "Success"),
      job(3, "test", "Failed"),
      job(4, "deploy", "Manual"),
    ];
    expect(stages(jobs)).toEqual([
      { name: "build", status: "Success" },
      { name: "test", status: "Failed" },
      { name: "deploy", status: "Manual" },
    ]);
    expect(stageStatus(["Success", "Running"])).toBe("Running");
    expect(stageStatus(["Canceled", "Success"])).toBe("Canceled");
    expect(stageStatus(["Skipped", "Skipped"])).toBe("Skipped");
  });

  it("formats times and names", () => {
    expect(runTime(45)).toBe("45s");
    expect(runTime(252)).toBe("4m 12s");
    expect(runTime(3780)).toBe("1h 3m");
    expect(runTime(null)).toBeUndefined();
    expect(shortTime("2026-11-20T10:00:00Z")).toBe("2026-11-20 10:00");
    expect(initials("Ana Ruiz")).toBe("AR");
    expect(initials("krad")).toBe("KR");
  });
});

describe("review threads", () => {
  const placed = discussion("d1", [
    note({ id: 1, position: { old_path: null, new_path: "src/a.ts", old_line: null, new_line: 4 } }),
  ]);
  const resolved = discussion("d2", [
    note({ id: 2, resolved: true, position: { old_path: null, new_path: "src/a.ts", old_line: null, new_line: 9 } }),
  ]);
  const loose = discussion("d3", [note({ id: 3, body: "A general note\nsecond line", system: true }), note({ id: 4 })]);

  it("places discussions on a diff line", () => {
    expect(threadPlacement(placed)).toMatchObject({ path: "src/a.ts", side: "additions", lineNumber: 4 });
    expect(threadsForFile([placed, resolved, loose], "src/a.ts").map((item) => item.discussion.id)).toEqual(["d1", "d2"]);
    expect(threadPlacement(loose)).toBeUndefined();
  });

  it("counts unresolved threads and filters system notes", () => {
    expect(threadUnresolved(placed)).toBe(true);
    expect(threadResolved(resolved)).toBe(true);
    expect(unresolvedThreads([placed, resolved, loose])).toHaveLength(2);
    expect(discussionComments(loose).map((item) => item.id)).toEqual([4]);
    expect(threadExcerpt(loose)).toBe("Looks good");
  });
});

describe("review diffs", () => {
  it("adds file headers for the diff viewer", () => {
    expect(changePatch(change)).toBe("--- a/src/a.ts\n+++ b/src/a.ts\n@@ -1 +1 @@\n-old\n+new\n");
    expect(changePatch({ ...change, new_file: true })).toContain("--- /dev/null\n+++ b/src/a.ts");
    expect(changePatch({ ...change, deleted_file: true })).toContain("--- a/src/a.ts\n+++ /dev/null");
    expect(changePatch({ ...change, diff: "diff --git a/x b/x\n" })).toBe("diff --git a/x b/x\n");
  });

  it("names files and renamed changes", () => {
    expect(fileBase("src/deep/file.ts")).toBe("file.ts");
    expect(changeCaption(change)).toBe("src/a.ts");
    expect(changeCaption({ ...change, renamed_file: true, old_path: "src/old.ts", new_path: "src/new.ts" })).toBe(
      "src/old.ts → src/new.ts",
    );
  });
});

describe("review state", () => {
  const base = { environment: "main", root: "/repo" };

  const answer = (value: ReviewAnswered["answer"], requestId = 1): ReviewAnswered => ({
    request: requestId,
    ...base,
    answer: value,
  });

  it("reduces answers into the review state", () => {
    const probed = applyReviewAnswer(EMPTY_REVIEW, answer({ answer: "probed", host: "Github" }));
    expect(probed.probed).toBe("Github");
    const connected = applyReviewAnswer(
      probed,
      answer({ answer: "connected", connection: { connection: "ready", host: "Github", me: author } }),
    );
    expect(connected.connection).toMatchObject({ state: "ready", host: "Github" });
    const listed = applyReviewAnswer(
      connected,
      answer({ answer: "listed", listed: { fetched: "ready", value: { project: "krad/ade", requests: [request()] } } }),
    );
    expect(listed.listed?.fetched).toBe("ready");
    const facts = applyReviewAnswer(
      listed,
      answer({
        answer: "facts",
        iid: 7,
        facts: {
          fetched: "ready",
          value: {
            pipeline: "Success",
            approvals: { approved: true, approvals_required: 1, approvals_left: 0, approved_by: [{ user: author }] },
          },
        },
      }),
    );
    expect(facts.facts[7]?.pipeline).toBe("Success");
    const written = applyReviewAnswer(facts, answer({ answer: "written", failure: "No permission" }, 4));
    expect(written.lastWrite).toEqual({ request: 4, failure: "No permission" });
    const fixing = fixStart({ ...written, fixing: [2] }, 3);
    expect(fixing.fixing).toEqual([2, 3]);
    const fixed = applyReviewAnswer(
      fixing,
      answer({ answer: "fixed", job: 3, fix: { fix: "no_branch", branch: "review-screen" } }, 5),
    );
    expect(fixed.fixing).toEqual([2]);
    expect(fixed.lastFix).toMatchObject({ request: 5, job: 3 });
  });

  it("maps connections, logins, keys and permissions", () => {
    expect(reviewConnection({ connection: "signed_out", reason: "expired" })).toEqual({ state: "signed_out", reason: "expired" });
    expect(reviewConnection({ connection: "failed", message: "down" })).toEqual({ state: "failed", message: "down" });
    expect(applyCodeHostLogin({}, { host: "Gitlab", state: { login: "signed_out" }, news: null })).toEqual({
      Gitlab: { login: "signed_out" },
    });
    expect(reviewKey("main", "/repo")).not.toBe(reviewKey("other", "/repo"));
    expect(reviewAllows(["read", "drive"])).toBe(true);
    expect(reviewAllows(["read"])).toBe(false);
  });

  it("turns fix outcomes into notices", () => {
    expect(fixNotice({ fix: "sent", branch: "main" })).toEqual({ level: "info", text: "Sent the failure to the agent on main" });
    expect(fixNotice({ fix: "in_fork", fork: "me/repo" }).text).toContain("me/repo");
    expect(fixNotice({ fix: "no_repository" }).level).toBe("warning");
    expect(fixNotice({ fix: "failed", message: "boom" })).toEqual({ level: "error", text: "boom" });
  });
});
