import type { AgentPreset } from "../../protocol/AgentPreset";
import type { CodeHost } from "../../protocol/CodeHost";
import type { CodeHostCommand } from "../../protocol/CodeHostCommand";
import type { Command } from "../../protocol/Command";
import type { DiscussionId } from "../../protocol/DiscussionId";
import type { GitlabSignIn } from "../../protocol/GitlabSignIn";
import type { JobId } from "../../protocol/JobId";
import type { MergeOptions } from "../../protocol/MergeOptions";
import type { MergeRequestIid } from "../../protocol/MergeRequestIid";
import type { MergeRequestQuery } from "../../protocol/MergeRequestQuery";
import type { RequestRef } from "../../protocol/RequestRef";
import type { ReviewAct } from "../../protocol/ReviewAct";
import type { ReviewCommand } from "../../protocol/ReviewCommand";
import type { ReviewWrite } from "../../protocol/ReviewWrite";

export type ReviewEditCommand = { area: "review" } & ReviewCommand;
export type CodeHostEditCommand = { area: "code_host" } & CodeHostCommand;

function reviewCommand(environment: string, root: string, act: ReviewAct): ReviewEditCommand {
  return { area: "review", environment, root, act };
}

export function probeReviewCommand(environment: string, root: string): ReviewEditCommand {
  return reviewCommand(environment, root, { verb: "probe" });
}

export function connectReviewCommand(environment: string, root: string): ReviewEditCommand {
  return reviewCommand(environment, root, { verb: "connect" });
}

export function listReviewCommand(environment: string, root: string, query: MergeRequestQuery): ReviewEditCommand {
  return reviewCommand(environment, root, { verb: "list", query });
}

export function factsReviewCommand(
  environment: string,
  root: string,
  project: string,
  iids: readonly MergeRequestIid[],
): ReviewEditCommand {
  return reviewCommand(environment, root, { verb: "facts", project, iids: [...iids] });
}

export function detailReviewCommand(environment: string, root: string, request: RequestRef): ReviewEditCommand {
  return reviewCommand(environment, root, { verb: "detail", request });
}

export function issuesReviewCommand(environment: string, root: string): ReviewEditCommand {
  return reviewCommand(environment, root, { verb: "issues" });
}

function writeReviewCommand(environment: string, root: string, request: RequestRef, write: ReviewWrite): ReviewEditCommand {
  return reviewCommand(environment, root, { verb: "write", request, write });
}

export function commentReviewCommand(environment: string, root: string, request: RequestRef, body: string): ReviewEditCommand | undefined {
  if (body.trim() === "") return undefined;
  return writeReviewCommand(environment, root, request, { write: "comment", body });
}

export function replyReviewCommand(
  environment: string,
  root: string,
  request: RequestRef,
  discussion: DiscussionId,
  body: string,
): ReviewEditCommand | undefined {
  if (body.trim() === "") return undefined;
  return writeReviewCommand(environment, root, request, { write: "reply", discussion, body });
}

export function resolveReviewCommand(
  environment: string,
  root: string,
  request: RequestRef,
  discussion: DiscussionId,
): ReviewEditCommand {
  return writeReviewCommand(environment, root, request, { write: "resolve", discussion });
}

export function approveReviewCommand(environment: string, root: string, request: RequestRef): ReviewEditCommand {
  return writeReviewCommand(environment, root, request, { write: "approve" });
}

export function revokeReviewCommand(environment: string, root: string, request: RequestRef): ReviewEditCommand {
  return writeReviewCommand(environment, root, request, { write: "revoke" });
}

export function mergeReviewCommand(
  environment: string,
  root: string,
  request: RequestRef,
  options: MergeOptions,
): ReviewEditCommand {
  return writeReviewCommand(environment, root, request, { write: "merge", options });
}

export function fixJobCommand(
  environment: string,
  root: string,
  request: RequestRef,
  job: JobId,
  harness: AgentPreset,
): ReviewEditCommand {
  return reviewCommand(environment, root, { verb: "fix_job", request, job, harness });
}

function codeHostCommand(command: CodeHostCommand): CodeHostEditCommand {
  return { area: "code_host", ...command };
}

export function checkCodeHostCommand(host: CodeHost): CodeHostEditCommand {
  return codeHostCommand({ verb: "check", host });
}

export function signInCodeHostCommand(host: CodeHost, method: GitlabSignIn = "browser"): CodeHostEditCommand {
  return codeHostCommand(
    host === "Github" ? { verb: "sign_in", with: { with: "github_device" } } : { verb: "sign_in", with: { with: "gitlab", method } },
  );
}

export function cancelCodeHostCommand(host: CodeHost): CodeHostEditCommand {
  return codeHostCommand({ verb: "cancel", host });
}

export function signOutCodeHostCommand(host: CodeHost): Command {
  return codeHostCommand({ verb: "sign_out", host });
}
