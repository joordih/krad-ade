import type { AgentState } from "../protocol/AgentState";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { Session } from "../protocol/Session";
import type { TerminalGroup } from "../protocol/TerminalGroup";
import type { TerminalNode } from "../protocol/TerminalNode";
import { environmentNamed, sessionIn } from "./environments";
import { workerNest } from "./workerNest";
import { LOCAL, runnerKey, type RuntimeKey } from "./runtimes";
import type { AppState } from "./store";

export type SessionItem = {
  runtime: RuntimeKey;
  environment: string;
  session: Session;
  nodes: TerminalNode[];
  state: AgentState;
  cloud: boolean;
};

export type GroupItem = {
  environment: string;
  group: TerminalGroup | undefined;
  cloud?: true;
  sessions: SessionItem[];
};

const CLOUD_GROUP = "Cloud";
const UNGROUPED = "Ungrouped";
const STATE_WEIGHT: Record<AgentState, number> = { WaitingForInput: 3, Working: 2, Done: 1, Idle: 0 };

export function sessionNodes(environment: EnvironmentData, session: Session): TerminalNode[] {
  const ids = session.tabs.tabs.flatMap((tab) => tab.tiles.map((tile) => tile.id));
  return ids
    .map((id) => environment.nodes.find((node) => node.id === id))
    .filter((node): node is TerminalNode => node !== undefined);
}

export function strongest(nodes: TerminalNode[]): AgentState {
  return nodes.reduce<AgentState>((best, node) => (STATE_WEIGHT[node.state] > STATE_WEIGHT[best] ? node.state : best), "Idle");
}

export function shownNode(nodes: TerminalNode[], session: Session, picked?: number): TerminalNode | undefined {
  return (
    nodes.find((node) => node.id === picked) ??
    nodes.find((node) => node.id === session.last_chat) ??
    nodes.find((node) => node.kind === "Chat") ??
    nodes[0]
  );
}

export function sessionOfTerminal(environment: EnvironmentData, terminal: number): Session | undefined {
  return (environment.sessions ?? []).find((session) =>
    session.tabs.tabs.some((tab) => tab.tiles.some((tile) => tile.id === terminal)),
  );
}

function item(runtime: RuntimeKey, environment: EnvironmentData, session: Session, cloud: boolean): SessionItem {
  const nodes = sessionNodes(environment, session);
  return { runtime, environment: environment.name, session, nodes, state: strongest(nodes), cloud };
}

export function groupsOf(state: AppState, environment: string): GroupItem[] {
  const local = environmentNamed(state.views[LOCAL]?.environments, environment);
  if (!local) return [];
  const reached = new Set(
    Object.entries(state.views)
      .filter(([key, view]) => key !== LOCAL && view.snapshot)
      .map(([key]) => key),
  );
  const groups: GroupItem[] = local.groups.map((group) => ({ environment, group, sessions: [] }));
  const nest = workerNest(local);
  const ungrouped: GroupItem = { environment, group: undefined, sessions: [] };
  const cloud: GroupItem = { environment, group: undefined, cloud: true, sessions: [] };
  const place = (id: number | null | undefined, placed: SessionItem) => {
    const known = groups.find((candidate) => candidate.group?.id === id);
    (known ?? (placed.cloud ? cloud : ungrouped)).sessions.push(placed);
  };
  for (const session of local.sessions ?? []) {
    if (session.cloud && reached.has(runnerKey(session.cloud.runner))) continue;
    place(nest.homes.get(session.id) ?? session.group, item(LOCAL, local, session, session.cloud != null));
  }
  for (const [key, view] of Object.entries(state.views)) {
    if (key === LOCAL || !view.snapshot) continue;
    for (const hosted of view.snapshot.hosted) {
      if (hosted.origin && hosted.origin.environment !== environment) continue;
      const runnerEnvironment = view.environments.find((known) => known.name === hosted.environment);
      const session = runnerEnvironment?.sessions?.find((known) => known.id === hosted.session);
      if (!runnerEnvironment || !session) continue;
      place(hosted.origin?.group, item(key, runnerEnvironment, session, true));
    }
  }
  const projects = groups.filter(({ group, sessions }) => sessions.length > 0 || !group || !nest.groups.has(group.id));
  return [...projects, ...[ungrouped, cloud].filter((loose) => loose.sessions.length > 0)];
}

export function groupTitle({ group, cloud }: Pick<GroupItem, "group" | "cloud">): string {
  return group?.name ?? (cloud ? CLOUD_GROUP : UNGROUPED);
}

export type SessionPlace = { runtime: RuntimeKey; environment: string; session: number };

export function placedSession(state: AppState, place: SessionPlace | undefined) {
  if (!place) return undefined;
  const environment = environmentNamed(state.views[place.runtime]?.environments, place.environment);
  const session = sessionIn(environment, place.session);
  return environment && session ? { environment, session } : undefined;
}

export function terminalSession(state: AppState, runtime: RuntimeKey, environment: string, terminal: number): Session | undefined {
  const known = environmentNamed(state.views[runtime]?.environments, environment);
  return known ? sessionOfTerminal(known, terminal) : undefined;
}

export function environmentNames(state: AppState): string[] {
  return (state.views[LOCAL]?.environments ?? []).map((environment) => environment.name);
}
