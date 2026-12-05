import type { CloudNews } from "../protocol/CloudNews";
import type { CloudRunnerId } from "../protocol/CloudRunnerId";
import type { RunnerNotice } from "../protocol/RunnerNotice";
import type { RunnerRemoved } from "../protocol/RunnerRemoved";
import type { ToastInput } from "./toasts";

const AT_LIMIT = "You already run as many cloud sessions as Settings allows; close one first";
const NO_REMOTE = "The group has no git remote to clone on the runner";
const NO_SESSION = "Open a session first";
const ALREADY_CLOUD = "This session already runs in the cloud";
const NO_GROUP = "Only a session in a group can go to the cloud";
const NOT_CLOUD = "This session does not run in the cloud";
export const RUNNER_NOT_READY = "The cloud runner is not connected yet; try again once it is ready";
const NO_REPO = "The group's repository is not known yet";
const REMOTE_UNREAD_PREFIX = "Could not read the group's git remote: ";
const PREPARING_PREFIX = "Preparing the cloud session on ";
const HOSTED_PREFIX = "The cloud session now runs on ";
const RUNNER_FAILED_START_PREFIX = "The cloud session could not start on ";
const PUSHING = "Pushing the session's branch from the runner…";
const PUSHED_PREFIX = "Pushed ";
const OPENING = "Opening a pull request for the session…";
const OPENED_PREFIX = "Opened ";
const BRINGING = "Bringing the session's branch to this computer…";
const BROUGHT_HOME_PREFIX = "The branch is now a worktree group: ";
const OPEN_ACTION = "Open";

const TOKEN_KEPT_PREFIX = "New Claude Code chats on ";
const TOKEN_KEPT_SUFFIX = " use the long-lived token";
const TOKEN_FORGOTTEN = "The long-lived Claude Code token was forgotten";
const TOKEN_NOT_KEPT_PREFIX = "Could not keep the token: ";
const TOKEN_NOT_FORGOTTEN_PREFIX = "Could not forget the token: ";
const SIGN_IN_FORWARDED_PREFIX = "The browser can now finish the sign-in through ";
const RUNNER_REMOVED = "Cloud runner removed";

export type CloudNotice = { toast: ToastInput; open?: string };

export function cloudNewsNotice(news: CloudNews, nameOf: (runner: CloudRunnerId) => string): CloudNotice | undefined {
  switch (news.news) {
    case "at_limit":
      return { toast: { level: "warning", text: AT_LIMIT } };
    case "no_remote":
      return { toast: { level: "warning", text: NO_REMOTE } };
    case "no_session":
      return { toast: { level: "warning", text: NO_SESSION } };
    case "already_cloud":
      return { toast: { level: "warning", text: ALREADY_CLOUD } };
    case "no_group":
      return { toast: { level: "warning", text: NO_GROUP } };
    case "not_cloud":
      return { toast: { level: "warning", text: NOT_CLOUD } };
    case "runner_not_ready":
      return { toast: { level: "warning", text: RUNNER_NOT_READY } };
    case "no_repo":
      return { toast: { level: "warning", text: NO_REPO } };
    case "remote_unread":
      return { toast: { level: "error", text: `${REMOTE_UNREAD_PREFIX}${news.error}` } };
    case "preparing":
      return { toast: { level: "info", text: `${PREPARING_PREFIX}${nameOf(news.runner)}…` } };
    case "hosted":
      return { toast: { level: "success", text: `${HOSTED_PREFIX}${nameOf(news.runner)}` } };
    case "runner_failed":
      return { toast: { level: "error", text: `${RUNNER_FAILED_START_PREFIX}${nameOf(news.runner)}: Failed: ${news.reason}` } };
    case "not_prepared":
      return { toast: { level: "error", text: news.error } };
    case "patch_problem":
      return { toast: { level: "warning", text: news.problem } };
    case "pushing":
      return { toast: { level: "info", text: PUSHING } };
    case "pushed":
      return { toast: { level: "success", text: `${PUSHED_PREFIX}${news.branch}` } };
    case "opening":
      return { toast: { level: "info", text: OPENING } };
    case "request_opened":
      return {
        toast: {
          level: "success",
          text: `${OPENED_PREFIX}${news.url}`,
          action: { label: OPEN_ACTION, run: () => window.open(news.url, "_blank", "noopener") },
        },
        open: news.url,
      };
    case "bringing":
      return { toast: { level: "info", text: BRINGING } };
    case "brought_home":
      return { toast: { level: "success", text: `${BROUGHT_HOME_PREFIX}${news.branch}` } };
    case "result_failed":
      return { toast: { level: "error", text: news.error } };
  }
}

export function runnerNewsNotice(notice: RunnerNotice, nameOf: (runner: CloudRunnerId) => string): ToastInput | undefined {
  const news = notice.news;
  switch (news.news) {
    case "claude_token_kept":
      return { level: "success", text: `${TOKEN_KEPT_PREFIX}${nameOf(notice.runner)}${TOKEN_KEPT_SUFFIX}` };
    case "claude_token_forgotten":
      return { level: "success", text: TOKEN_FORGOTTEN };
    case "claude_token_not_kept":
      return { level: "error", text: `${TOKEN_NOT_KEPT_PREFIX}${news.error}` };
    case "claude_token_not_forgotten":
      return { level: "error", text: `${TOKEN_NOT_FORGOTTEN_PREFIX}${news.error}` };
    case "sign_in_forwarded":
      return { level: "info", text: `${SIGN_IN_FORWARDED_PREFIX}${news.url}` };
    case "sign_in_not_forwarded":
      return { level: "warning", text: news.message };
  }
}

export function runnerRemovedNotice(removed: RunnerRemoved): ToastInput {
  return removed.problem === null
    ? { level: "success", text: RUNNER_REMOVED }
    : { level: "error", text: removed.problem };
}
