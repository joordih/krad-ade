import { describe, expect, it } from "vitest";
import {
  approveReviewCommand,
  cancelCodeHostCommand,
  checkCodeHostCommand,
  commentReviewCommand,
  connectReviewCommand,
  detailReviewCommand,
  factsReviewCommand,
  fixJobCommand,
  issuesReviewCommand,
  listReviewCommand,
  mergeReviewCommand,
  probeReviewCommand,
  replyReviewCommand,
  resolveReviewCommand,
  revokeReviewCommand,
  signInCodeHostCommand,
  signOutCodeHostCommand,
} from "./review";

const request = { project: "krad/ade", iid: 12 };

describe("review commands", () => {
  it("builds the read verbs of a review", () => {
    expect(probeReviewCommand("main", "/repo")).toEqual({ area: "review", environment: "main", root: "/repo", act: { verb: "probe" } });
    expect(connectReviewCommand("main", "/repo").act).toEqual({ verb: "connect" });
    expect(listReviewCommand("main", "/repo", { state: "Opened", scope: "All", reviewer: null }).act).toEqual({
      verb: "list",
      query: { state: "Opened", scope: "All", reviewer: null },
    });
    expect(factsReviewCommand("main", "/repo", "krad/ade", [12, 13]).act).toEqual({
      verb: "facts",
      project: "krad/ade",
      iids: [12, 13],
    });
    expect(detailReviewCommand("main", "/repo", request).act).toEqual({ verb: "detail", request });
    expect(issuesReviewCommand("main", "/repo").act).toEqual({ verb: "issues" });
  });

  it("builds writes and refuses empty bodies", () => {
    expect(commentReviewCommand("main", "/repo", request, "Hi")?.act).toEqual({
      verb: "write",
      request,
      write: { write: "comment", body: "Hi" },
    });
    expect(commentReviewCommand("main", "/repo", request, "   ")).toBeUndefined();
    expect(replyReviewCommand("main", "/repo", request, "d1", "Reply")?.act).toEqual({
      verb: "write",
      request,
      write: { write: "reply", discussion: "d1", body: "Reply" },
    });
    expect(replyReviewCommand("main", "/repo", request, "d1", "")).toBeUndefined();
    expect(resolveReviewCommand("main", "/repo", request, "d1").act).toEqual({
      verb: "write",
      request,
      write: { write: "resolve", discussion: "d1" },
    });
    expect(approveReviewCommand("main", "/repo", request).act).toMatchObject({ write: { write: "approve" } });
    expect(revokeReviewCommand("main", "/repo", request).act).toMatchObject({ write: { write: "revoke" } });
    expect(
      mergeReviewCommand("main", "/repo", request, { sha: "abc", squash: true, should_remove_source_branch: false }).act,
    ).toEqual({
      verb: "write",
      request,
      write: { write: "merge", options: { sha: "abc", squash: true, should_remove_source_branch: false } },
    });
  });

  it("asks an agent to fix a failed job", () => {
    expect(fixJobCommand("main", "/repo", request, 44, "Codex").act).toEqual({
      verb: "fix_job",
      request,
      job: 44,
      harness: "Codex",
    });
  });
});

describe("code host commands", () => {
  it("checks, signs in and out of each host", () => {
    expect(checkCodeHostCommand("Github")).toEqual({ area: "code_host", verb: "check", host: "Github" });
    expect(signInCodeHostCommand("Github")).toEqual({
      area: "code_host",
      verb: "sign_in",
      with: { with: "github_device" },
    });
    expect(signInCodeHostCommand("Gitlab")).toEqual({
      area: "code_host",
      verb: "sign_in",
      with: { with: "gitlab", method: "browser" },
    });
    expect(signInCodeHostCommand("Gitlab", "device_code")).toEqual({
      area: "code_host",
      verb: "sign_in",
      with: { with: "gitlab", method: "device_code" },
    });
    expect(cancelCodeHostCommand("Gitlab")).toEqual({ area: "code_host", verb: "cancel", host: "Gitlab" });
    expect(signOutCodeHostCommand("Github")).toEqual({ area: "code_host", verb: "sign_out", host: "Github" });
  });
});
