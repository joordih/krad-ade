import { describe, expect, it } from "vitest";
import type { HarnessCheck } from "../protocol/HarnessCheck";
import type { HarnessChecked } from "../protocol/HarnessChecked";
import type { HarnessHealth } from "../protocol/HarnessHealth";
import type { HealthPlace } from "../protocol/HealthPlace";
import {
  applyHealth,
  CHECKED_HARNESSES,
  DEFAULT_HEALTH_SPOT,
  harnessReady,
  healthCheckFor,
  healthFromSnapshot,
  healthIsReady,
  healthLine,
  healthPlaceOf,
  healthRows,
  hostLabel,
  issuesOf,
  onboardingStep,
  parseWslPath,
  placeHint,
  setupOf,
  THIS_COMPUTER,
  versionAtLeast,
  versionText,
} from "./health";

function found(major: number, minor: number, patch: number, signIn: "signed_in" | "signed_out" | "unknown"): HarnessHealth {
  return { found: { version: { major, minor, patch }, sign_in: signIn } };
}

function checkOf(health: HarnessHealth | HarnessCheck): HarnessCheck {
  if (typeof health !== "string" && "state" in health) return health;
  return { state: "done", health: health as HarnessHealth };
}

function checked(
  health: HarnessHealth | HarnessCheck,
  place: HealthPlace = THIS_COMPUTER,
  harness: HarnessChecked["harness"] = "ClaudeCode",
): HarnessChecked {
  return { place, harness, check: checkOf(health) };
}

describe("health versions", () => {
  it("compares versions part by part", () => {
    expect(versionAtLeast({ major: 2, minor: 1, patch: 41 }, { major: 2, minor: 1, patch: 41 })).toBe(true);
    expect(versionAtLeast({ major: 2, minor: 1, patch: 40 }, { major: 2, minor: 1, patch: 41 })).toBe(false);
    expect(versionAtLeast({ major: 3, minor: 0, patch: 0 }, { major: 2, minor: 9, patch: 9 })).toBe(true);
    expect(versionText({ major: 2, minor: 1, patch: 319 })).toBe("2.1.319");
  });

  it("knows the minimum and commands of each checked harness", () => {
    expect(CHECKED_HARNESSES).toEqual(["ClaudeCode", "Codex", "Opencode", "Antigravity", "CommandCode"]);
    expect(setupOf("ClaudeCode")?.minimum).toEqual({ major: 2, minor: 1, patch: 41 });
    expect(setupOf("Codex")?.install).toBe("npm install -g @openai/codex");
    expect(setupOf("Opencode")?.signIn).toBe("opencode auth login");
    expect(setupOf("Antigravity")?.update).toBe("agy update");
    expect(setupOf("CommandCode")?.signIn).toBe("commandcode login");
    expect(setupOf("Shell")).toBeUndefined();
  });
});

describe("health issues", () => {
  it("turns missing and off-path checks into issues", () => {
    expect(issuesOf("missing", setupOf("ClaudeCode")!.minimum)).toEqual([{ kind: "not_installed" }]);
    expect(issuesOf({ off_path: { program: "/opt/claude" } }, setupOf("ClaudeCode")!.minimum)).toEqual([
      { kind: "not_on_path", program: "/opt/claude" },
    ]);
  });

  it("joins an old version and a missing sign in with '. '", () => {
    const line = healthLine(setupOf("ClaudeCode")!, checkOf(found(2, 0, 0, "signed_out")));
    expect(line.detail).toContain("Version 2.0.0 is older than 2.1.41");
    expect(line.detail).toBe(
      "Version 2.0.0 is older than 2.1.41, the oldest the app supports. Update it with claude update. Not signed in. Sign in from a terminal with claude auth login",
    );
    expect(line.fix).toBe("claude update");
  });

  it("offers the install, folder, update and sign-in fix in that order", () => {
    expect(healthLine(setupOf("ClaudeCode")!, checkOf("missing")).fix).toBe("npm install -g @anthropic-ai/claude-code");
    expect(healthLine(setupOf("ClaudeCode")!, checkOf({ off_path: { program: "/home/u/.local/bin/claude" } })).fix).toBe(
      "/home/u/.local/bin",
    );
    expect(healthLine(setupOf("Codex")!, checkOf(found(0, 39, 0, "signed_in"))).fix).toBe(
      "npm install -g @openai/codex@latest",
    );
    expect(healthLine(setupOf("Codex")!, checkOf(found(0, 40, 0, "signed_out"))).fix).toBe("codex login");
  });

  it("shows a ready version and ignores unknown details", () => {
    expect(healthLine(setupOf("ClaudeCode")!, checkOf(found(2, 1, 319, "signed_in")))).toEqual({
      detail: "Ready · version 2.1.319",
    });
    expect(healthLine(setupOf("ClaudeCode")!, checkOf(found(2, 1, 319, "unknown"))).detail).toBe(
      "Couldn't tell whether it's signed in",
    );
    expect(healthLine(setupOf("ClaudeCode")!, checkOf({ found: { version: null, sign_in: "signed_in" } })).detail).toBe(
      "Couldn't read its version",
    );
  });

  it("says when a check has not run or is running", () => {
    expect(healthLine(setupOf("ClaudeCode")!, undefined).detail).toBe("Not checked yet");
    expect(healthLine(setupOf("ClaudeCode")!, { state: "checking" }).detail).toBe("Checking…");
    expect(healthLine(setupOf("ClaudeCode")!, { state: "forgotten" }).detail).toBe("Not checked yet");
  });

  it("counts only blocking issues against readiness", () => {
    const minimum = setupOf("ClaudeCode")!.minimum;
    expect(healthIsReady(found(2, 1, 319, "signed_in"), minimum)).toBe(true);
    expect(healthIsReady({ found: { version: null, sign_in: "unknown" } }, minimum)).toBe(true);
    expect(healthIsReady(found(2, 0, 0, "signed_in"), minimum)).toBe(false);
    expect(healthIsReady(found(2, 1, 319, "signed_out"), minimum)).toBe(false);
    expect(harnessReady("ClaudeCode", { state: "done", health: found(2, 1, 319, "signed_in") })).toBe(true);
    expect(harnessReady("ClaudeCode", { state: "checking" })).toBe(false);
  });
});

describe("health places", () => {
  it("parses UNC WSL roots and keeps other roots on this computer", () => {
    expect(parseWslPath("\\\\wsl.localhost\\Ubuntu\\home\\raul")).toEqual({ distro: "Ubuntu" });
    expect(parseWslPath("\\\\wsl$\\Debian\\srv")).toEqual({ distro: "Debian" });
    expect(parseWslPath("\\\\server\\share\\repo")).toBeUndefined();
    expect(parseWslPath("/home/raul/repo")).toBeUndefined();
    expect(healthPlaceOf(undefined, "/home/raul/repo")).toBe(THIS_COMPUTER);
    expect(healthPlaceOf({ host: { kind: "local" } } as never, "\\\\wsl.localhost\\Ubuntu\\repo")).toEqual({
      kind: "wsl",
      distro: "Ubuntu",
    });
  });

  it("uses the remote host for a non-local environment", () => {
    const host = { kind: "ssh" as const, destination: "devbox" };
    expect(healthPlaceOf({ host } as never, "/repo")).toEqual({ kind: "ssh", host });
    expect(hostLabel(host)).toBe("devbox");
    expect(hostLabel({ kind: "local" })).toBe("this computer");
    expect(placeHint(THIS_COMPUTER)).toContain("Each agent CLI on this computer:");
    expect(placeHint({ kind: "wsl", distro: "Ubuntu" })).toContain("Each agent CLI in WSL Ubuntu:");
    expect(placeHint({ kind: "ssh", host })).toContain("Each agent CLI on devbox:");
  });
});

describe("health state", () => {
  it("upserts a check and forgets it when asked", () => {
    const first = checked("missing");
    const done = checked(found(2, 1, 319, "signed_in"));
    expect(applyHealth(applyHealth([], first), done)).toEqual([done]);
    expect(applyHealth([done], checked({ state: "forgotten" }))).toEqual([]);
    expect(healthCheckFor([done], THIS_COMPUTER, "ClaudeCode")?.state).toBe("done");
  });

  it("hydrates a snapshot and replaces repeated keys", () => {
    const done = checked(found(2, 1, 319, "signed_in"));
    expect(healthFromSnapshot({ checks: [done, done] })).toEqual([done]);
    expect(healthRows([done], THIS_COMPUTER)).toHaveLength(5);
  });

  it("builds rows for every checked harness with its line", () => {
    const rows = healthRows([], THIS_COMPUTER);
    expect(rows.map((row) => row.harness)).toEqual([...CHECKED_HARNESSES]);
    expect(rows[0]?.line).toEqual({ detail: "Not checked yet" });
  });

  it("waits for every check, skips when one is ready and shows when none is", () => {
    const missing = checked("missing", THIS_COMPUTER, "Codex");
    const ready = checked(found(2, 1, 319, "signed_in"));
    expect(onboardingStep([], THIS_COMPUTER)).toBe("wait");
    expect(onboardingStep([missing], THIS_COMPUTER)).toBe("wait");
    expect(onboardingStep([missing, ready], THIS_COMPUTER)).toBe("skip");
    const allMissing = CHECKED_HARNESSES.map((harness) => checked("missing", THIS_COMPUTER, harness));
    expect(onboardingStep(allMissing, THIS_COMPUTER)).toBe("show");
    expect(
      onboardingStep(
        CHECKED_HARNESSES.map((harness) =>
          checked(found(0, 1, 0, "signed_out"), THIS_COMPUTER, harness),
        ),
        THIS_COMPUTER,
      ),
    ).toBe("show");
  });

  it("keeps only the checks of one place", () => {
    const local = checked("missing");
    const remote = checked("missing", { kind: "ssh", host: { kind: "ssh", destination: "box" } });
    expect(healthFromSnapshot({ checks: [local, remote] })).toHaveLength(2);
    expect(healthCheckFor([local, remote], THIS_COMPUTER, "ClaudeCode")).toBe(local.check);
    expect(DEFAULT_HEALTH_SPOT).toEqual({});
  });
});
