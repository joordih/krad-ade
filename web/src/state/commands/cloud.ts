import type { AgentRef } from "../../protocol/AgentRef";
import type { CloudCommand } from "../../protocol/CloudCommand";
import type { CloudDraftId } from "../../protocol/CloudDraftId";
import type { CloudReach } from "../../protocol/CloudReach";
import type { CloudRunnerId } from "../../protocol/CloudRunnerId";
import type { FirstChat } from "../../protocol/FirstChat";
import type { HostedSession } from "../../protocol/HostedSession";
import type { PatchAnswer } from "../../protocol/PatchAnswer";
import type { RunnerCli } from "../../protocol/RunnerCli";
import type { RunnerCommand } from "../../protocol/RunnerCommand";
import type { SentPrompt } from "../../protocol/SentPrompt";
import type { SessionId } from "../../protocol/SessionId";
import { claudeTokenError } from "../cloudRunners";

export type CloudEditCommand = { area: "cloud" } & CloudCommand;
export type RunnerEditCommand = { area: "runner" } & RunnerCommand;

const CLOUD_AREA = "cloud";
const RUNNER_AREA = "runner";
export const RUNTIME_REACH: CloudReach = "runtime";

export function createCloudSessionCommand(
  environment: string,
  group: number,
  runner: CloudRunnerId,
  first: FirstChat | null = null,
): CloudEditCommand {
  return { area: CLOUD_AREA, verb: "create", environment, group, runner, reach: RUNTIME_REACH, first };
}

export function sendToCloudCommand(
  environment: string,
  session: SessionId,
  runner: CloudRunnerId,
  prompt: SentPrompt | null = null,
): CloudEditCommand {
  return { area: CLOUD_AREA, verb: "send", environment, session, runner, prompt };
}

export function hostCloudSessionCommand(session: HostedSession): CloudEditCommand {
  return { area: CLOUD_AREA, verb: "host", session };
}

export function answerCloudPatchCommand(draft: CloudDraftId, answer: PatchAnswer): CloudEditCommand {
  return { area: CLOUD_AREA, verb: "answer_patch", draft, answer };
}

export function pushCloudBranchCommand(environment: string, session: SessionId): CloudEditCommand {
  return { area: CLOUD_AREA, verb: "push", environment, session };
}

export function openCloudRequestCommand(environment: string, session: SessionId): CloudEditCommand {
  return { area: CLOUD_AREA, verb: "open_request", environment, session };
}

export function bringCloudHomeCommand(environment: string, session: SessionId): CloudEditCommand {
  return { area: CLOUD_AREA, verb: "bring_home", environment, session };
}

export function ensureRunnerCommand(runner: CloudRunnerId): RunnerEditCommand {
  return { area: RUNNER_AREA, verb: "ensure", runner };
}

export function reconnectRunnerCommand(runner: CloudRunnerId): RunnerEditCommand {
  return { area: RUNNER_AREA, verb: "reconnect", runner };
}

export function removeRunnerCommand(runner: CloudRunnerId): RunnerEditCommand {
  return { area: RUNNER_AREA, verb: "remove", runner };
}

export function checkRunnerLoginsCommand(runner: CloudRunnerId): RunnerEditCommand {
  return { area: RUNNER_AREA, verb: "check_logins", runner };
}

export function keepClaudeTokenCommand(runner: CloudRunnerId, token: string): RunnerEditCommand | undefined {
  const trimmed = token.trim();
  if (claudeTokenError(trimmed) !== undefined) return undefined;
  return { area: RUNNER_AREA, verb: "keep_claude_token", runner, token: trimmed };
}

export function forgetClaudeTokenCommand(runner: CloudRunnerId): RunnerEditCommand {
  return { area: RUNNER_AREA, verb: "forget_claude_token", runner };
}

export function openRunnerSignInCommand(terminal: AgentRef, runner: CloudRunnerId, cli: RunnerCli): RunnerEditCommand {
  return { area: RUNNER_AREA, verb: "open_sign_in", terminal, runner, cli };
}

export function openClaudeSetupCommand(terminal: AgentRef): RunnerEditCommand {
  return { area: RUNNER_AREA, verb: "open_claude_setup", terminal };
}
