import type { AgentPreset } from "../protocol/AgentPreset";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { HarnessCheck } from "../protocol/HarnessCheck";
import type { HarnessChecked } from "../protocol/HarnessChecked";
import type { HarnessHealth } from "../protocol/HarnessHealth";
import type { HarnessSpot } from "../protocol/HarnessSpot";
import type { HarnessVersion } from "../protocol/HarnessVersion";
import type { HealthPlace } from "../protocol/HealthPlace";
import type { HealthSnapshot } from "../protocol/HealthSnapshot";
import type { Host } from "../protocol/Host";

export type HealthSetup = {
  minimum: HarnessVersion;
  install: string;
  update: string;
  signIn: string;
};

export type HealthIssue =
  | { kind: "not_installed" }
  | { kind: "not_on_path"; program: string }
  | { kind: "unknown_version" }
  | { kind: "too_old"; found: HarnessVersion; minimum: HarnessVersion }
  | { kind: "signed_out" }
  | { kind: "sign_in_unknown" };

export type HealthLine = { detail: string; fix?: string };

export type HealthRow = {
  harness: AgentPreset;
  setup: HealthSetup;
  line: HealthLine;
};

export type OnboardingStep = "wait" | "skip" | "show";

export type Health = HarnessChecked[];

export const EMPTY_HEALTH: Health = [];

export const THIS_COMPUTER: HealthPlace = { kind: "this_computer" };

export const DEFAULT_HEALTH_SPOT: HarnessSpot = {};

export const CHECKED_HARNESSES: readonly AgentPreset[] = [
  "ClaudeCode",
  "Codex",
  "Opencode",
  "Antigravity",
  "CommandCode",
];

const SETUPS: Partial<Record<AgentPreset, HealthSetup>> = {
  ClaudeCode: {
    minimum: { major: 2, minor: 1, patch: 41 },
    install: "npm install -g @anthropic-ai/claude-code",
    update: "claude update",
    signIn: "claude auth login",
  },
  Codex: {
    minimum: { major: 0, minor: 40, patch: 0 },
    install: "npm install -g @openai/codex",
    update: "npm install -g @openai/codex@latest",
    signIn: "codex login",
  },
  Opencode: {
    minimum: { major: 1, minor: 0, patch: 0 },
    install: "npm install -g opencode-ai",
    update: "opencode upgrade",
    signIn: "opencode auth login",
  },
  Antigravity: {
    minimum: { major: 1, minor: 5, patch: 0 },
    install: "curl -fsSL https://antigravity.google/cli/install.sh | bash",
    update: "agy update",
    signIn: "agy acp --login",
  },
  CommandCode: {
    minimum: { major: 1, minor: 0, patch: 0 },
    install: "npm i -g command-code@latest",
    update: "commandcode update",
    signIn: "commandcode login",
  },
};

const NOT_CHECKED = "Not checked yet";
const CHECKING = "Checking…";
const READY = "Ready";
const VERSION_WORD = "version";
const UNKNOWN_VERSION = "Couldn't read its version";
const SIGN_IN_UNKNOWN = "Couldn't tell whether it's signed in";
const DETAIL_SEPARATOR = " · ";
const ISSUE_SEPARATOR = ". ";
const UNKNOWN_FOLDER = "its folder";
const THIS_COMPUTER_LABEL = "this computer";
const HOST_HINT = "Each agent CLI on";
const WSL_HINT = "Each agent CLI in WSL";
const CHECKS_HINT = "whether it is installed, which version it runs and whether you are signed in.";
const WSL_HOSTS = ["wsl.localhost", "wsl$"];
const UNC_PREFIX = "\\\\";
const LINUX_SEPARATOR = "/";
const WINDOWS_SEPARATOR = "\\";
const PARENT_SEPARATORS = [LINUX_SEPARATOR, WINDOWS_SEPARATOR];

export function versionText(version: HarnessVersion): string {
  return `${version.major}.${version.minor}.${version.patch}`;
}

export function versionAtLeast(found: HarnessVersion, minimum: HarnessVersion): boolean {
  if (found.major !== minimum.major) return found.major > minimum.major;
  if (found.minor !== minimum.minor) return found.minor > minimum.minor;
  return found.patch >= minimum.patch;
}

export function setupOf(harness: AgentPreset): HealthSetup | undefined {
  return SETUPS[harness];
}

export function issuesOf(health: HarnessHealth, minimum: HarnessVersion): HealthIssue[] {
  if (health === "missing") return [{ kind: "not_installed" }];
  if ("off_path" in health) return [{ kind: "not_on_path", program: health.off_path.program }];
  const issues: HealthIssue[] = [];
  if (health.found.version === null) {
    issues.push({ kind: "unknown_version" });
  } else if (!versionAtLeast(health.found.version, minimum)) {
    issues.push({ kind: "too_old", found: health.found.version, minimum });
  }
  if (health.found.sign_in === "signed_out") issues.push({ kind: "signed_out" });
  if (health.found.sign_in === "unknown") issues.push({ kind: "sign_in_unknown" });
  return issues;
}

export function blocksSetup(issue: HealthIssue): boolean {
  return issue.kind !== "unknown_version" && issue.kind !== "sign_in_unknown";
}

export function healthIsReady(health: HarnessHealth, minimum: HarnessVersion): boolean {
  return !issuesOf(health, minimum).some(blocksSetup);
}

export function harnessReady(harness: AgentPreset, checked: HarnessCheck | undefined): boolean {
  const setup = setupOf(harness);
  if (!setup || checked?.state !== "done") return false;
  return healthIsReady(checked.health, setup.minimum);
}

function parentOf(program: string): string | undefined {
  let cut = -1;
  for (const separator of PARENT_SEPARATORS) cut = Math.max(cut, program.lastIndexOf(separator));
  if (cut < 0) return undefined;
  return program.slice(0, cut) || LINUX_SEPARATOR;
}

function issueText(issue: HealthIssue, setup: HealthSetup): string {
  if (issue.kind === "not_installed") return `Not found on PATH. Install it with ${setup.install}`;
  if (issue.kind === "not_on_path") {
    const folder = parentOf(issue.program) ?? UNKNOWN_FOLDER;
    return `Installed at ${issue.program} but not on PATH. Add ${folder} to PATH in your shell profile`;
  }
  if (issue.kind === "too_old") {
    return `Version ${versionText(issue.found)} is older than ${versionText(issue.minimum)}, the oldest the app supports. Update it with ${setup.update}`;
  }
  if (issue.kind === "signed_out") return `Not signed in. Sign in from a terminal with ${setup.signIn}`;
  if (issue.kind === "unknown_version") return UNKNOWN_VERSION;
  return SIGN_IN_UNKNOWN;
}

function issueFix(issue: HealthIssue, setup: HealthSetup): string | undefined {
  if (issue.kind === "not_installed") return setup.install;
  if (issue.kind === "not_on_path") return parentOf(issue.program);
  if (issue.kind === "too_old") return setup.update;
  if (issue.kind === "signed_out") return setup.signIn;
  return undefined;
}

function readyDetail(health: HarnessHealth): string {
  if (typeof health === "object" && "found" in health && health.found.version !== null) {
    return `${READY}${DETAIL_SEPARATOR}${VERSION_WORD} ${versionText(health.found.version)}`;
  }
  return READY;
}

export function healthLine(setup: HealthSetup, checked: HarnessCheck | undefined): HealthLine {
  if (!checked || checked.state === "forgotten") return { detail: NOT_CHECKED };
  if (checked.state === "checking") return { detail: CHECKING };
  const issues = issuesOf(checked.health, setup.minimum);
  if (issues.length === 0) return { detail: readyDetail(checked.health) };
  return {
    detail: issues.map((issue) => issueText(issue, setup)).join(ISSUE_SEPARATOR),
    fix: issues.map((issue) => issueFix(issue, setup)).find((fix) => fix !== undefined),
  };
}

export function parseWslPath(root: string | undefined): { distro: string } | undefined {
  if (!root) return undefined;
  const text = root.replaceAll(LINUX_SEPARATOR, WINDOWS_SEPARATOR);
  if (!text.startsWith(UNC_PREFIX)) return undefined;
  const parts = text.slice(UNC_PREFIX.length).split(WINDOWS_SEPARATOR).filter(Boolean);
  if (!WSL_HOSTS.includes((parts[0] ?? "").toLowerCase())) return undefined;
  const distro = parts[1];
  return distro ? { distro } : undefined;
}

export function healthPlaceOf(environment: EnvironmentData | undefined, root: string | undefined): HealthPlace {
  const host = environment?.host;
  if (host && host.kind !== "local") return { kind: "ssh", host };
  const wsl = parseWslPath(root);
  return wsl ? { kind: "wsl", distro: wsl.distro } : THIS_COMPUTER;
}

export function hostLabel(host: Host): string {
  if (host.kind === "local") return THIS_COMPUTER_LABEL;
  if (host.kind === "ssh") return host.destination;
  if (host.kind === "wsl") return `WSL: ${host.distro}`;
  return host.machine.label;
}

export function placeHint(place: HealthPlace): string {
  if (place.kind === "this_computer") return `${HOST_HINT} ${THIS_COMPUTER_LABEL}: ${CHECKS_HINT}`;
  if (place.kind === "wsl") return `${WSL_HINT} ${place.distro}: ${CHECKS_HINT}`;
  return `${HOST_HINT} ${hostLabel(place.host)}: ${CHECKS_HINT}`;
}

export function sameHealthPlace(left: HealthPlace, right: HealthPlace): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

export function healthCheckFor(
  health: Health,
  place: HealthPlace,
  harness: AgentPreset,
): HarnessCheck | undefined {
  return health.find((known) => known.harness === harness && sameHealthPlace(known.place, place))?.check;
}

export function healthChecksAt(health: Health, place: HealthPlace): Health {
  return health.filter((known) => sameHealthPlace(known.place, place));
}

export function applyHealth(health: Health, checked: HarnessChecked): Health {
  const rest = health.filter(
    (known) => known.harness !== checked.harness || !sameHealthPlace(known.place, checked.place),
  );
  return checked.check.state === "forgotten" ? rest : [...rest, checked];
}

export function healthFromSnapshot(snapshot: HealthSnapshot): Health {
  return snapshot.checks.reduce<Health>((health, checked) => applyHealth(health, checked), EMPTY_HEALTH);
}

export function healthRows(health: Health, place: HealthPlace): HealthRow[] {
  return CHECKED_HARNESSES.flatMap((harness) => {
    const setup = setupOf(harness);
    if (!setup) return [];
    return [{ harness, setup, line: healthLine(setup, healthCheckFor(health, place, harness)) }];
  });
}

export function onboardingStep(health: Health, place: HealthPlace): OnboardingStep {
  const checks = CHECKED_HARNESSES.map((harness) => ({ harness, check: healthCheckFor(health, place, harness) }));
  if (checks.some(({ harness, check }) => harnessReady(harness, check))) return "skip";
  if (checks.every(({ check }) => check?.state === "done")) return "show";
  return "wait";
}

export function healthSpot(environment: string | undefined, root: string | undefined): HarnessSpot {
  return {
    environment: environment ?? null,
    root: root ?? null,
  };
}
