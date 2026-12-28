import type { ArchivedChat } from "../protocol/ArchivedChat";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { GroupId } from "../protocol/GroupId";
import type { TerminalGroup } from "../protocol/TerminalGroup";
import type { Worker } from "../protocol/Worker";
import { sessionIn } from "./environments";
import { workersOf } from "./workers";

export const WORKTREE_CHANGED = "That worktree is in use or no longer belongs to this worker, so it was kept.";

function archivedByOthers(environment: EnvironmentData, group: GroupId, worker: Worker): boolean {
  const isOwn = (chat: ArchivedChat) => chat.resume === worker.reopen?.resume;
  const { sessions = [], chats = [] } = environment.archive ?? {};
  return (
    sessions.some((session) => {
      const kept = [...(session.chats ?? []), ...(session.workers ?? [])];
      return session.group === group && !(kept.length > 0 && kept.every(isOwn));
    }) || chats.some((loose) => loose.group === group && !isOwn(loose.chat))
  );
}

function usedByOthers(environment: EnvironmentData, group: GroupId, worker: Worker): boolean {
  const sessions = environment.sessions ?? [];
  return (
    sessions.some((session) => session.group === group) ||
    environment.nodes.some((node) => node.group === group) ||
    sessions
      .flatMap(workersOf)
      .some((other) => other.terminal !== worker.terminal && other.reopen?.group === group) ||
    archivedByOthers(environment, group, worker)
  );
}

export function removableWorktree(
  environment: EnvironmentData | undefined,
  lead: number,
  terminal: number,
): TerminalGroup | undefined {
  const session = sessionIn(environment, lead);
  const worker = workersOf(session).find((known) => known.terminal === terminal);
  const group = worker?.reopen?.group;
  if (!environment || !session || !worker || worker.session != null || group == null) return undefined;
  if (group === session.group || usedByOthers(environment, group, worker)) return undefined;
  return environment.groups.find((known) => known.id === group && known.worktree != null);
}
