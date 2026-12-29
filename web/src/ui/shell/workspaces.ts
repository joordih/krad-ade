import type { EnvironmentHost } from "../../protocol/EnvironmentHost";
import type { HostState } from "../../protocol/HostState";
import type { EnvironmentData } from "../../protocol/EnvironmentData";
import { hostLabel } from "../../state/health";

export type WorkspaceEntry = {
  name: string;
  remote: boolean;
  detail: string | undefined;
  offline: boolean;
};

const CONNECTING = "Connecting…";
const OFFLINE = "Offline";

const HOST_PROBLEM: Record<HostState["state"], string | undefined> = {
  not_shown: undefined,
  connecting: CONNECTING,
  signing_in: CONNECTING,
  signed_in: CONNECTING,
  connected: undefined,
  reconnecting: CONNECTING,
  disconnected: OFFLINE,
  failed: OFFLINE,
};

export function workspaceEntries(
  environments: readonly Pick<EnvironmentData, "name" | "host">[],
  hosts: readonly Pick<EnvironmentHost, "environment" | "state">[],
): WorkspaceEntry[] {
  return environments.map(({ name, host }) => {
    if (!host || host.kind === "local") return { name, remote: false, detail: undefined, offline: false };
    const state = hosts.find((known) => known.environment === name)?.state;
    const problem = state && HOST_PROBLEM[state.state];
    return { name, remote: true, detail: problem ?? hostLabel(host), offline: problem === OFFLINE };
  });
}
