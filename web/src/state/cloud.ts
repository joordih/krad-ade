import type { AgentState } from "../protocol/AgentState";
import type { CloudDraftId } from "../protocol/CloudDraftId";
import type { CloudOpened } from "../protocol/CloudOpened";
import type { CloudRunnerId } from "../protocol/CloudRunnerId";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { Host } from "../protocol/Host";
import type { HostedSummary } from "../protocol/HostedSummary";
import type { Snapshot } from "../protocol/Snapshot";
import type { TerminalGroup } from "../protocol/TerminalGroup";
import { cloudRunners, runnerLabel, runnerState } from "./cloudRunners";
import { hasGitRead, hasRemote } from "./git";
import { LOCAL, runnerOf, type RuntimeKey } from "./runtimes";

export type CloudState = {
  drafts: CloudDraftId[];
  opened: CloudOpened | undefined;
};

export const EMPTY_CLOUD: CloudState = { drafts: [], opened: undefined };

export function cloudOffered(state: CloudState, draft: CloudDraftId): CloudState {
  if (state.drafts.includes(draft)) return state;
  return { ...state, drafts: [...state.drafts, draft] };
}

export function cloudAnswered(state: CloudState, draft: CloudDraftId): CloudState {
  return { ...state, drafts: state.drafts.filter((known) => known !== draft) };
}

export function cloudOpened(state: CloudState, opened: CloudOpened): CloudState {
  return { ...state, opened };
}

export type CloudViewState = {
  snapshot: Snapshot | undefined;
  build?: string;
};

export type CloudViews = Record<RuntimeKey, CloudViewState>;

export type CloudSession = {
  runner: CloudRunnerId;
  runtime: RuntimeKey;
  hosted: HostedSummary;
  state: AgentState;
  local: { environment: string; session: number } | undefined;
};

export type LocalSession = {
  runtime: RuntimeKey;
  environment: string;
  session: {
    id: number;
    group: number | null;
    cloud?: { runner: CloudRunnerId } | null;
  };
  cloud: boolean;
};

export type LocalView = {
  snapshot: Snapshot | undefined;
  environments: EnvironmentData[];
};

export type GroupCloudChoice = {
  runner: CloudRunnerId;
  label: string;
  detail: string;
};

export type GroupCloud = {
  blocked: string | undefined;
  choices: GroupCloudChoice[];
};

export type CloudSessionAction =
  | { kind: "blocked"; label: string; detail: string }
  | { kind: "send"; runner: CloudRunnerId; label: string; detail: string }
  | { kind: "push"; label: string }
  | { kind: "open_request"; label: string }
  | { kind: "bring_home"; label: string };

export const SEND_TO_CLOUD = "Send to cloud…";
export const PUSH_BRANCH = "Push branch";
export const OPEN_PULL_REQUEST = "Open pull request";
export const BRING_TO_LOCAL = "Bring to local";
export const NEW_CLOUD_SESSION = "New cloud session…";
export const ADD_RUNNER_DETAIL = "Add a cloud runner in Settings";
export const NO_REMOTE_DETAIL = "The group has no git remote";
export const NO_REPO_DETAIL = "The group's repository is not known yet";

const LOCAL_HOST: Host = { kind: "local" };

function localEnvironment(view: LocalView | undefined, name: string): EnvironmentData | undefined {
  return view?.environments.find((known) => known.name === name);
}

function environmentHost(view: LocalView | undefined, name: string): Host {
  return localEnvironment(view, name)?.host ?? LOCAL_HOST;
}

export function groupCloud(view: LocalView | undefined, environment: string, group: TerminalGroup): GroupCloud {
  const runners = cloudRunners(view?.snapshot?.settings);
  if (runners.length === 0) return { blocked: ADD_RUNNER_DETAIL, choices: [] };
  if (!view?.snapshot) return { blocked: NO_REPO_DETAIL, choices: [] };
  const host = environmentHost(view, environment);
  if (!hasGitRead(view.snapshot.git, host, group.root)) return { blocked: NO_REPO_DETAIL, choices: [] };
  if (!hasRemote(view.snapshot.git, host, group.root)) return { blocked: NO_REMOTE_DETAIL, choices: [] };
  const shown = view.snapshot.runners.shown;
  return {
    blocked: undefined,
    choices: runners.map((runner) => ({
      runner: runner.id,
      label: runner.name.trim() !== "" ? runner.name : String(runner.id),
      detail: runnerLabel(runnerState(shown, runner.id)),
    })),
  };
}

export function cloudSessionActions(view: LocalView | undefined, item: LocalSession, canDrive: boolean): CloudSessionAction[] {
  if (!canDrive || item.runtime !== LOCAL) return [];
  const settings = view?.snapshot?.settings;
  const runners = cloudRunners(settings);
  if (item.cloud) {
    const placement = item.session.cloud;
    if (!placement || !runners.some((runner) => runner.id === placement.runner)) return [];
    return [
      { kind: "push", label: PUSH_BRANCH },
      { kind: "open_request", label: OPEN_PULL_REQUEST },
      { kind: "bring_home", label: BRING_TO_LOCAL },
    ];
  }
  const groupId = item.session.group;
  if (groupId === null) return [];
  if (runners.length === 0) return [{ kind: "blocked", label: SEND_TO_CLOUD, detail: ADD_RUNNER_DETAIL }];
  const environment = localEnvironment(view, item.environment);
  const group = environment?.groups.find((known) => known.id === groupId);
  if (!environment || !group || !view?.snapshot) return [{ kind: "blocked", label: SEND_TO_CLOUD, detail: NO_REPO_DETAIL }];
  const host = environment.host ?? LOCAL_HOST;
  if (!hasGitRead(view.snapshot.git, host, group.root)) {
    return [{ kind: "blocked", label: SEND_TO_CLOUD, detail: NO_REPO_DETAIL }];
  }
  if (!hasRemote(view.snapshot.git, host, group.root)) {
    return [{ kind: "blocked", label: SEND_TO_CLOUD, detail: NO_REMOTE_DETAIL }];
  }
  return runners.map((runner) => ({
    kind: "send",
    runner: runner.id,
    label: SEND_TO_CLOUD,
    detail: runner.name.trim() !== "" ? runner.name : String(runner.id),
  }));
}

function placementMatches(item: LocalSession, runner: CloudRunnerId, hosted: HostedSummary): boolean {
  const placement = item.session.cloud;
  if (!placement || placement.runner !== runner) return false;
  if (!hosted.origin) return true;
  return item.environment === hosted.origin.environment && item.session.group === hosted.origin.group;
}

function localFor(views: CloudViews, runner: CloudRunnerId, hosted: HostedSummary): { environment: string; session: number } | undefined {
  const local = views[LOCAL]?.snapshot;
  if (!local) return undefined;
  for (const environment of local.environments) {
    for (const session of environment.sessions ?? []) {
      const item: LocalSession = { runtime: LOCAL, environment: environment.name, session, cloud: true };
      if (placementMatches(item, runner, hosted)) return { environment: environment.name, session: session.id };
    }
  }
  return undefined;
}

export function cloudSessions(views: CloudViews): CloudSession[] {
  const found: CloudSession[] = [];
  for (const [runtime, view] of Object.entries(views)) {
    const runner = runnerOf(runtime);
    if (runner === undefined || !view.snapshot) continue;
    for (const hosted of view.snapshot.hosted) {
      const chat = hosted.chats[hosted.chats.length - 1];
      found.push({
        runner,
        runtime,
        hosted,
        state: chat?.target.state ?? "Idle",
        local: localFor(views, runner, hosted),
      });
    }
  }
  return found;
}

export function cloudSessionPlace(session: CloudSession): { runtime: RuntimeKey; environment: string; session: number } {
  return { runtime: session.runtime, environment: session.hosted.environment, session: session.hosted.session };
}

export function hostedCloudItem(views: CloudViews, item: LocalSession): LocalSession | undefined {
  if (item.runtime === LOCAL) return item;
  const hosted = cloudSessions(views).find(
    (known) => known.runtime === item.runtime && known.hosted.environment === item.environment && known.hosted.session === item.session.id,
  );
  if (!hosted?.local) return undefined;
  return {
    runtime: LOCAL,
    environment: hosted.local.environment,
    session: {
      id: hosted.local.session,
      group: hosted.hosted.origin?.group ?? null,
      cloud: { runner: hosted.runner },
    },
    cloud: true,
  };
}
