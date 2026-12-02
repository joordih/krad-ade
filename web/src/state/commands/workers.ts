import type { AgentCommand } from "../../protocol/AgentCommand";
import type { AgentPreset } from "../../protocol/AgentPreset";
import type { AgentRef } from "../../protocol/AgentRef";
import type { AskAnswer } from "../../protocol/AskAnswer";
import type { BusCommand } from "../../protocol/BusCommand";
import type { Command } from "../../protocol/Command";
import type { EnvironmentName } from "../../protocol/EnvironmentName";
import type { GroupId } from "../../protocol/GroupId";
import type { ModelId } from "../../protocol/ModelId";
import type { PendingAsk } from "../../protocol/PendingAsk";
import type { Response } from "../../protocol/Response";
import type { ResumeId } from "../../protocol/ResumeId";
import type { TerminalNode } from "../../protocol/TerminalNode";
import type { ToolDecision } from "../../protocol/ToolDecision";
import type { WhenWorking } from "../../protocol/WhenWorking";
import type { Worker } from "../../protocol/Worker";
import type { WorktreeFate } from "../../protocol/WorktreeFate";
import { removeWorktreeCommand } from "./git";
import {
  closeNodeCommands,
  nodeTitle,
  openChatCommand,
  type NodeEditCommand,
  type SessionEditCommand,
} from "./sessions";

export type AgentAreaCommand = { area: "agent" } & AgentCommand;
export type BusAreaCommand = { area: "bus" } & BusCommand;

const DEFAULT_WHEN_WORKING: WhenWorking = "refuse";
const DEFAULT_WORKTREE_FATE: WorktreeFate = "keep";
const TEXT_SCALE = 1;
export const DELEGATION_REFUSED = "This browser does not answer agent requests.";

export function spawnWorkerCommand(
  environment: EnvironmentName,
  lead: number,
  preset: AgentPreset,
  task: string,
  worktree: string | null = null,
): AgentAreaCommand | undefined {
  const trimmed = task.trim();
  if (!trimmed) return undefined;
  return { area: "agent", environment, lead, act: { verb: "start_worker", agent: preset, worktree, task: trimmed } };
}

export function closeWorkerCommand(
  environment: EnvironmentName,
  lead: number,
  worker: number,
  whenWorking: WhenWorking = DEFAULT_WHEN_WORKING,
  worktree: WorktreeFate = DEFAULT_WORKTREE_FATE,
): AgentAreaCommand {
  return {
    area: "agent",
    environment,
    lead,
    act: { verb: "close_worker", worker, when_working: whenWorking, worktree },
  };
}

export function reopenWorkerNode(worker: Worker, label: string): TerminalNode | undefined {
  const reopen = worker.reopen;
  if (!reopen) return undefined;
  return {
    id: worker.terminal,
    title: nodeTitle(label, worker.terminal),
    state: "Idle",
    harness: reopen.harness,
    resume: reopen.resume,
    group: reopen.group ?? null,
    text_scale: TEXT_SCALE,
    kind: "Chat",
  };
}

function resumeCommand(environment: EnvironmentName, terminal: number, resume: ResumeId): NodeEditCommand {
  return { area: "node", environment, edit: { verb: "resume_worker", terminal, resume } };
}

export function reopenWorkerCommands(
  environment: EnvironmentName,
  lead: number,
  nextSession: number,
  worker: Worker,
  label: string,
  newResumeId: () => ResumeId,
): Command[] {
  const node = reopenWorkerNode(worker, label);
  const reopen = worker.reopen;
  if (!node || !reopen) return [];
  const open: NodeEditCommand = {
    area: "node",
    environment,
    edit: {
      verb: "open",
      node,
      place: {
        at: "worker",
        session: nextSession,
        spawn: { lead, task: worker.task },
        cloud: null,
      },
    },
  };
  const chat: AgentRef = { environment, terminal: worker.terminal };
  return [open, resumeCommand(environment, worker.terminal, reopen.resume), openChatCommand(chat, node, newResumeId, reopen.harness)];
}

export function stopWorkerCommands(environment: EnvironmentName, workers: readonly Worker[]): Command[] {
  return workers
    .filter((worker) => worker.session != null)
    .flatMap((worker) => closeNodeCommands(environment, worker.terminal));
}

export function dismissLeadCommand(environment: EnvironmentName, session: number): SessionEditCommand {
  return { area: "session", environment, edit: { verb: "dismiss_lead", session } };
}

export function makeLeadCommand(
  environment: EnvironmentName,
  session: number,
  terminal: number,
  preset: AgentPreset,
  model: ModelId | null,
): SessionEditCommand {
  return {
    area: "session",
    environment,
    edit: { verb: "make_lead", session, lead: { preset, model, workers: [], terminal } },
  };
}

export function answerWorkerAskCommand(ask: PendingAsk, answer: AskAnswer): BusAreaCommand {
  return { area: "bus", verb: "answer", ask: ask.ask, answer };
}

export function decideWorkerAskCommand(ask: PendingAsk, decision: ToolDecision): BusAreaCommand {
  return { area: "bus", verb: "answer_ask", ask: ask.ask, decision };
}

export function removeWorkerWorktreeCommand(environment: EnvironmentName, group: GroupId): Command {
  return removeWorktreeCommand(environment, group);
}

export function respondDelegationCommand(delegation: number, response: Response): BusAreaCommand {
  return { area: "bus", verb: "respond", delegation, response };
}

export function refuseDelegationCommand(delegation: number, message = DELEGATION_REFUSED): BusAreaCommand {
  return respondDelegationCommand(delegation, { Error: { code: "unsupported", message } });
}
