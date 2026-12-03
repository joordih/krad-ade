import type { CloudRunner } from "../protocol/CloudRunner";
import type { CloudRunnerId } from "../protocol/CloudRunnerId";
import type { CliLogin } from "../protocol/CliLogin";
import type { OfflineWebhooks } from "../protocol/OfflineWebhooks";
import type { RunnerBusShown } from "../protocol/RunnerBusShown";
import type { RunnerCli } from "../protocol/RunnerCli";
import type { RunnerLogin } from "../protocol/RunnerLogin";
import type { RunnerLogins } from "../protocol/RunnerLogins";
import type { RunnerShown } from "../protocol/RunnerShown";
import type { RunnerState } from "../protocol/RunnerState";
import type { RunnersSnapshot } from "../protocol/RunnersSnapshot";
import type { Settings } from "../protocol/Settings";
import type { CloudViewState } from "./cloud";

const RUNNER_UNKNOWN = "In a state this version does not know";
const RUNNER_NOT_CONNECTED = "Not connected";
const RUNNER_CONNECTING = "Connecting";
const RUNNER_SIGNING_IN = "Signing in…: answer ssh in the sign-in dialog";
const RUNNER_INSTALLING = "Installing the runner";
const RUNNER_READY = "Ready";
const RUNNER_UPDATE_PENDING = "Ready; the update starts once no session runs";
const RUNNER_FAILED_PREFIX = "Failed: ";
const REACHING = "Reaching its runtime";
const RUNTIME_PREFIX = "Runtime ";
const RUNTIME_UNKNOWN = "unknown";
const SESSION_COUNT_ONE = " session";
const SESSION_COUNT_MANY = " sessions";

const LINGER_WARNING =
  "The host does not keep user services running after you log out, so sessions stop with your last SSH login. Ask its administrator to run `loginctl enable-linger` for your user.";

const LOGIN_LABEL: Record<RunnerLogin, string> = {
  signed_out: "Needs sign-in",
  signed_in: "Signed in",
  checking: "Checking…",
  unknown: "Unknown",
  missing: "Not installed",
};
const LOGIN_ORDER: readonly RunnerLogin[] = ["signed_out", "signed_in", "checking", "unknown", "missing"];
const LOGIN_GROUP_SEPARATOR = " · ";
const LOGIN_NAME_SEPARATOR = ", ";
const LOGIN_LABEL_SEPARATOR = ": ";

const CLI_LABEL: Record<RunnerCli, string> = {
  claude: "Claude Code",
  codex: "Codex",
  opencode: "opencode",
  github: "GitHub CLI",
  gitlab: "GitLab CLI",
};

export const TOKEN_EMPTY = "Paste the token claude setup-token printed";
export const TOKEN_MALFORMED = "A Claude Code token is one word of printable characters, without spaces";
const TOKEN_MAX = 512;
const TOKEN_PRINTABLE = /^[\x21-\x7e]+$/;

const OFFLINE_SEND: OfflineWebhooks = "send";
const OFFLINE_OFF: OfflineWebhooks = "off";

const RUNNER_NAME_MAX = 64;
const RUNNER_NAME_EMPTY = "Enter a name for the cloud runner";
const RUNNER_NAME_LONG = "Keep the name to 64 characters";
const DESTINATION_EMPTY = "Enter the SSH destination";
const DESTINATION_OPTION = "The SSH destination cannot start with '-'";
const DESTINATION_SPACE = "The SSH destination cannot contain spaces";
const DESTINATION_NO_HOST = "The SSH destination has no host";
const DESTINATION_PORT = "The SSH port is a number from 1 to 65535";
const CLOUD_MAX_SESSIONS = 4;
const OPTION_PREFIX = "-";
const USER_SEPARATOR = "@";
const PORT_SEPARATOR = ":";
const BRACKET_OPEN = "[";
const BRACKET_CLOSE = "]";
const PORT_MIN = 1;
const PORT_MAX = 65535;

export function cloudRunners(settings: Settings | undefined): CloudRunner[] {
  return settings?.cloud?.runners ?? [];
}

export function runnerName(settings: Settings | undefined, runner: CloudRunnerId): string {
  const found = cloudRunners(settings).find((known) => known.id === runner);
  return found && found.name.trim() !== "" ? found.name : String(runner);
}

export function runnerState(shown: readonly { runner: CloudRunnerId; state: RunnerState }[], runner: CloudRunnerId): RunnerState | undefined {
  return shown.find((known) => known.runner === runner)?.state;
}

export function withRunnerShown(runners: RunnersSnapshot, shown: RunnerShown): RunnersSnapshot {
  return { ...runners, shown: [...runners.shown.filter((known) => known.runner !== shown.runner), shown] };
}

export function withoutRunnerShown(runners: RunnersSnapshot, runner: CloudRunnerId): RunnersSnapshot {
  return {
    shown: runners.shown.filter((known) => known.runner !== runner),
    buses: runners.buses.filter((known) => known.runner !== runner),
    logins: runners.logins.filter((known) => known.runner !== runner),
  };
}

export function withRunnerBus(runners: RunnersSnapshot, bus: RunnerBusShown): RunnersSnapshot {
  return { ...runners, buses: [...runners.buses.filter((known) => known.runner !== bus.runner), bus] };
}

export function withRunnerLogins(runners: RunnersSnapshot, logins: RunnerLogins): RunnersSnapshot {
  return { ...runners, logins: [...runners.logins.filter((known) => known.runner !== logins.runner), logins] };
}

export function runnerLabel(state: RunnerState | undefined): string {
  if (!state) return RUNNER_UNKNOWN;
  switch (state.state) {
    case "not_connected":
      return RUNNER_NOT_CONNECTED;
    case "connecting":
      return RUNNER_CONNECTING;
    case "signing_in":
      return RUNNER_SIGNING_IN;
    case "installing":
      return RUNNER_INSTALLING;
    case "ready":
      return RUNNER_READY;
    case "update_pending":
      return RUNNER_UPDATE_PENDING;
    case "failed":
      return `${RUNNER_FAILED_PREFIX}${state.reason}`;
  }
}

export function lingerWarning(state: RunnerState | undefined): string | undefined {
  if (state?.state !== "ready" && state?.state !== "update_pending") return undefined;
  return state.linger === "unavailable" ? LINGER_WARNING : undefined;
}

export function runnerReach(view: CloudViewState | undefined): string {
  if (!view?.snapshot) return REACHING;
  const sessions = view.snapshot.hosted.length;
  const noun = sessions === 1 ? SESSION_COUNT_ONE : SESSION_COUNT_MANY;
  return `${RUNTIME_PREFIX}${view.build ?? RUNTIME_UNKNOWN}, ${sessions}${noun}`;
}

export function cliLabel(cli: RunnerCli): string {
  return CLI_LABEL[cli];
}

export function runnerLogins(logins: RunnerLogins | undefined): readonly (CliLogin | { cli: "claude"; login: "signed_in" })[] {
  if (!logins) return [];
  if (!logins.claude_token) return logins.logins;
  return logins.logins.map((known) => (known.cli === "claude" ? { cli: known.cli, login: "signed_in" as const } : known));
}

export function runnerLogin(logins: RunnerLogins | undefined, cli: RunnerCli): RunnerLogin | undefined {
  if (cli === "claude" && logins?.claude_token) return "signed_in";
  return runnerLogins(logins).find((known) => known.cli === cli)?.login;
}

export function runnerHasClaudeToken(logins: RunnerLogins | undefined): boolean {
  return logins?.claude_token ?? false;
}

export function loginsSummary(logins: readonly CliLogin[]): string | undefined {
  if (logins.length === 0) return undefined;
  const groups: string[] = [];
  for (const login of LOGIN_ORDER) {
    const names = logins.filter((known) => known.login === login).map((known) => cliLabel(known.cli));
    if (names.length > 0) groups.push(`${LOGIN_LABEL[login]}${LOGIN_LABEL_SEPARATOR}${names.join(LOGIN_NAME_SEPARATOR)}`);
  }
  return groups.length === 0 ? undefined : groups.join(LOGIN_GROUP_SEPARATOR);
}

export function claudeTokenError(value: string): string | undefined {
  const token = value.trim();
  if (token === "") return TOKEN_EMPTY;
  if (token.length > TOKEN_MAX || !TOKEN_PRINTABLE.test(token)) return TOKEN_MALFORMED;
  return undefined;
}

export function runnerNameError(value: string): string | undefined {
  const name = value.trim();
  if (name === "") return RUNNER_NAME_EMPTY;
  if (name.length > RUNNER_NAME_MAX) return RUNNER_NAME_LONG;
  return undefined;
}

function portError(port: string): string | undefined {
  if (!/^\d+$/.test(port)) return DESTINATION_PORT;
  const parsed = Number(port);
  return parsed >= PORT_MIN && parsed <= PORT_MAX ? undefined : DESTINATION_PORT;
}

function destinationPortError(rest: string): string | undefined {
  if (rest.startsWith(BRACKET_OPEN)) {
    const end = rest.indexOf(BRACKET_CLOSE);
    if (end < 0) return DESTINATION_NO_HOST;
    const after = rest.slice(end + 1);
    if (after === "") return undefined;
    return after.startsWith(PORT_SEPARATOR) ? portError(after.slice(1)) : DESTINATION_PORT;
  }
  const separator = rest.indexOf(PORT_SEPARATOR);
  return separator < 0 ? undefined : portError(rest.slice(separator + 1));
}

export function sshDestinationError(value: string): string | undefined {
  const raw = value.trim();
  if (raw === "") return DESTINATION_EMPTY;
  if (/\s/.test(raw)) return DESTINATION_SPACE;
  const separator = raw.lastIndexOf(USER_SEPARATOR);
  const user = separator < 0 ? undefined : raw.slice(0, separator);
  const rest = separator < 0 ? raw : raw.slice(separator + 1);
  const host = rest.startsWith(BRACKET_OPEN) ? rest.slice(1, rest.indexOf(BRACKET_CLOSE)) : rest.split(PORT_SEPARATOR)[0] ?? "";
  if (host === "" || user === "") return DESTINATION_NO_HOST;
  if (raw.startsWith(OPTION_PREFIX) || host.startsWith(OPTION_PREFIX)) return DESTINATION_OPTION;
  return destinationPortError(rest);
}

export function withRunnerAdded(settings: Settings, name: string, destination: string): Settings {
  const cloud = settings.cloud ?? { max_sessions: CLOUD_MAX_SESSIONS };
  const highest = Math.max(0, cloud.last_id ?? 0, ...(cloud.runners ?? []).map((runner) => runner.id));
  const id = highest + 1;
  return {
    ...settings,
    cloud: {
      ...cloud,
      runners: [...(cloud.runners ?? []), { id, name: name.trim(), destination: destination.trim(), offline_webhooks: OFFLINE_OFF }],
      last_id: id,
    },
  };
}

export function withRunnerRemoved(settings: Settings, runner: CloudRunnerId): Settings {
  const cloud = settings.cloud;
  if (!cloud) return settings;
  return {
    ...settings,
    cloud: {
      ...cloud,
      runners: (cloud.runners ?? []).filter((known) => known.id !== runner),
      stopping: (cloud.stopping ?? []).filter((stop) => stop.runner !== runner),
    },
  };
}

export function withRunnerOfflineWebhooks(settings: Settings, runner: CloudRunnerId, send: boolean): Settings {
  const cloud = settings.cloud;
  if (!cloud) return settings;
  return {
    ...settings,
    cloud: {
      ...cloud,
      runners: (cloud.runners ?? []).map((known) =>
        known.id === runner ? { ...known, offline_webhooks: send ? OFFLINE_SEND : OFFLINE_OFF } : known,
      ),
    },
  };
}
