import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { GroupId } from "../protocol/GroupId";
import type { SessionId } from "../protocol/SessionId";
import { workersOf } from "./workers";

export type WorkerNest = {
  homes: ReadonlyMap<SessionId, GroupId | null>;
  groups: ReadonlySet<GroupId>;
};

export function workerNest(environment: EnvironmentData): WorkerNest {
  const sessions = environment.sessions ?? [];
  const known = new Map(sessions.map((session) => [session.id, session]));
  const leads = new Map<SessionId, SessionId>();
  for (const lead of sessions) {
    for (const { session } of workersOf(lead)) {
      if (session != null && session !== lead.id && known.has(session)) leads.set(session, lead.id);
    }
  }

  const homes = new Map<SessionId, GroupId | null>();
  for (const worker of leads.keys()) {
    const passed = new Set<SessionId>();
    let at = worker;
    for (let lead = leads.get(at); lead !== undefined && !passed.has(at); lead = leads.get(at)) {
      passed.add(at);
      at = lead;
    }
    homes.set(worker, known.get(at)?.group ?? null);
  }

  const archived = (environment.archive?.sessions ?? []).flatMap((session) => session.lead?.workers ?? []);
  const used = new Set<GroupId>();
  for (const worker of [...sessions.flatMap(workersOf), ...archived]) {
    if (worker.reopen?.group != null) used.add(worker.reopen.group);
  }
  const kept = new Set<GroupId>();
  for (const session of sessions) {
    if (session.group != null) (leads.has(session.id) ? used : kept).add(session.group);
  }
  const groups = environment.groups.filter(({ id, worktree }) => worktree != null && used.has(id) && !kept.has(id));
  return { homes, groups: new Set(groups.map(({ id }) => id)) };
}
