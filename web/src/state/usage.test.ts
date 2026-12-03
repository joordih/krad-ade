import { describe, expect, it } from "vitest";
import type { HostsSnapshot } from "../protocol/HostsSnapshot";
import type { PlanUsage } from "../protocol/PlanUsage";
import type { Settings } from "../protocol/Settings";
import type { UsageReading } from "../protocol/UsageReading";
import type { UsageShown } from "../protocol/UsageShown";
import type { UsageWindow } from "../protocol/UsageWindow";
import {
  alertIsOver,
  alertLine,
  applyUsage,
  failureCopy,
  leftText,
  liveAlert,
  rankedWindows,
  spanLabel,
  toneOf,
  usageBarShown,
  usageBlock,
  usageBlocks,
  usageHarnesses,
  usageShownFor,
  warnPercentOf,
  windowCell,
} from "./usage";

const HOST = { kind: "local" } as const;
const NOW = Date.UTC(2026, 0, 1, 12, 0, 0);
const NOW_SECONDS = Math.floor(NOW / 1000);

function window(overrides: Partial<UsageWindow> = {}): UsageWindow {
  return {
    span: "five_hours",
    scope: null,
    used: 20,
    resets_at: NOW_SECONDS + 600,
    limited: false,
    ...overrides,
  };
}

function usage(overrides: Partial<PlanUsage> = {}): PlanUsage {
  return { plan: "max", windows: [window()], alert: null, ...overrides };
}

function settings(indicator: "Shown" | "Hidden", warnAt = 80): Settings {
  return { plan_usage: { indicator, warn_at: warnAt, auto_resume: "Off" } } as Settings;
}

function shown(reading: UsageReading | null, harness: UsageShown["harness"] = "ClaudeCode"): UsageShown {
  return { host: HOST, harness, reading, note: null };
}

describe("usage time and tones", () => {
  it("prints the time left in the coarsest useful unit", () => {
    expect(leftText(0)).toBe("<1m");
    expect(leftText(59)).toBe("<1m");
    expect(leftText(60)).toBe("1m");
    expect(leftText(90)).toBe("1m");
    expect(leftText(3600)).toBe("1h 0m");
    expect(leftText(3660)).toBe("1h 1m");
    expect(leftText(86_400)).toBe("1d 0h");
    expect(leftText(90_000)).toBe("1d 1h");
  });

  it("turns calm at the warning percent and limit at a limit or a hundred", () => {
    expect(toneOf(window({ used: 79 }), 80)).toBe("calm");
    expect(toneOf(window({ used: 80 }), 80)).toBe("warn");
    expect(toneOf(window({ used: 100 }), 80)).toBe("limit");
    expect(toneOf(window({ used: 20, limited: true }), 80)).toBe("limit");
  });

  it("shows a cell with the reset only while it is still ahead", () => {
    expect(windowCell(window(), 80, NOW)).toEqual({ text: "20% 10m", tone: "calm" });
    expect(windowCell(window({ resets_at: NOW_SECONDS - 1 }), 80, NOW)).toEqual({ text: "20%", tone: "calm" });
    expect(windowCell(window({ used: 80 }), 80, NOW)).toEqual({ text: "80% 10m", tone: "warn" });
  });

  it("names every span and ranks scoped and lasting windows", () => {
    expect(spanLabel("five_hours")).toBe("5 hours");
    expect(spanLabel("weekly")).toBe("Weekly");
    expect(spanLabel({ named: "Daily" })).toBe("Daily");
    expect(spanLabel({ lasting: { secs: 7200, nanos: 0 } })).toBe("2h 0m");
    const ranked = rankedWindows(
      usage({
        windows: [
          window({ span: { named: "Daily" }, scope: "fast" }),
          window({ span: "monthly" }),
          window({ span: "rolling" }),
          window({ span: { lasting: { secs: 7200, nanos: 0 } } }),
          window({ span: { lasting: { secs: 3600, nanos: 0 } } }),
        ],
      }),
    );
    expect(ranked.map((entry) => spanLabel(entry.span))).toEqual(["Rolling", "1h 0m", "2h 0m", "Monthly", "Daily"]);
  });
});

describe("usage alerts and lines", () => {
  const alert = (overrides: Partial<NonNullable<PlanUsage["alert"]>> = {}): NonNullable<PlanUsage["alert"]> => ({
    status: "warning",
    resets_at: null,
    heard_at: { secs_since_epoch: NOW_SECONDS - 60, nanos_since_epoch: 0 },
    ...overrides,
  });

  it("keeps an untimed alert for half an hour after it was heard", () => {
    expect(liveAlert(usage({ alert: alert() }), NOW)).toBeDefined();
    expect(alertIsOver(alert(), NOW)).toBe(false);
    expect(alertIsOver(alert({ heard_at: { secs_since_epoch: NOW_SECONDS - 1800, nanos_since_epoch: 0 } }), NOW)).toBe(true);
    expect(liveAlert(usage({ alert: alert({ heard_at: { secs_since_epoch: NOW_SECONDS - 1800, nanos_since_epoch: 0 } }) }), NOW)).toBeUndefined();
  });

  it("stops an alert at its reset", () => {
    expect(alertIsOver(alert({ resets_at: NOW_SECONDS + 60 }), NOW)).toBe(false);
    expect(alertIsOver(alert({ resets_at: NOW_SECONDS }), NOW)).toBe(true);
    expect(alertLine(alert({ resets_at: NOW_SECONDS + 60 }), NOW)).toBe("Close to the limit · resets in 1m");
    expect(alertLine(alert({ status: "reached", resets_at: NOW_SECONDS }), NOW)).toBe("Limit reached · resets now");
  });

  it("explains each failure with its wording", () => {
    expect(failureCopy("signed_out", NOW)).toEqual({
      status: "Signed out",
      hint: "Sign in to the harness to see its subscription usage.",
    });
    expect(failureCopy("no_subscription", NOW).status).toBe("No plan");
    expect(failureCopy({ rate_limited: { retry_at: NOW_SECONDS + 120 } }, NOW).hint).toContain("again in 2m.");
    expect(failureCopy({ rate_limited: { retry_at: null } }, NOW).hint).toContain("again later.");
    expect(failureCopy("unreachable", NOW).status).toBe("Not available");
    expect(failureCopy("unrecognised", NOW).hint).toContain("cannot read");
  });
});

describe("usage blocks", () => {
  it("builds a fresh block from the primary window and unscoped cells", () => {
    const block = usageBlock({ harness: "ClaudeCode", reading: { fresh: usage() } }, 80, NOW);
    expect(block).toMatchObject({
      harness: "ClaudeCode",
      meter: { used: 20, tone: "calm" },
      cells: [{ text: "20% 10m", tone: "calm" }],
      stale: false,
    });
    expect(block.status).toBeUndefined();
    expect(block.tooltip).toBe("Claude Code · Plan: max\n5 hours 20% · resets in 10m");
  });

  it("forces the meter to the limit when a reached alert is live", () => {
    const block = usageBlock(
      {
        harness: "Codex",
        reading: { fresh: usage({ alert: { status: "reached", resets_at: null, heard_at: { secs_since_epoch: NOW_SECONDS, nanos_since_epoch: 0 } } }) },
      },
      80,
      NOW,
    );
    expect(block.meter.tone).toBe("limit");
    expect(block.tooltip.split("\n")[1]).toBe("Limit reached");
  });

  it("marks a failed read stale and keeps the last reading with its reason", () => {
    const block = usageBlock(
      {
        harness: "Opencode",
        reading: { failed: { last: usage(), reason: "unreachable" } },
        note: { broken: "Unexpected JSON" },
      },
      80,
      NOW,
    );
    expect(block.stale).toBe(true);
    expect(block.tooltip).toContain("The harness did not answer");
    expect(block.tooltip).toContain("Showing the last reading.");
    expect(block.tooltip.endsWith("\nUnexpected JSON")).toBe(true);
  });

  it("shows a failure as a status when there is no last reading", () => {
    const block = usageBlock({ harness: "ClaudeCode", reading: { failed: { last: null, reason: "signed_out" } } }, 80, NOW);
    expect(block).toMatchObject({ status: "Signed out", stale: true, cells: [], meter: { used: 0, tone: "calm" } });
    expect(block.tooltip).toBe("Claude Code\nSign in to the harness to see its subscription usage.");
  });

  it("shows each pending note", () => {
    expect(usageBlock({ harness: "ClaudeCode" }, 80, NOW).status).toBe("Reading…");
    expect(usageBlock({ harness: "ClaudeCode", note: "starting" }, 80, NOW).status).toBe("Starting…");
    expect(usageBlock({ harness: "ClaudeCode", note: "host_not_ready" }, 80, NOW).status).toBe("Not available");
    expect(usageBlock({ harness: "ClaudeCode", note: { broken: "No CLI" } }, 80, NOW).tooltip).toContain("No CLI");
  });
});

describe("usage state", () => {
  it("replaces the reading of the same host and harness", () => {
    const first = shown({ fresh: usage() });
    const second = shown({ failed: { last: null, reason: "unreachable" } });
    expect(applyUsage(applyUsage([], first), second)).toEqual([second]);
    expect(usageShownFor([first], HOST, "ClaudeCode")).toBe(first);
    expect(usageShownFor([first], HOST, "Codex")).toBeUndefined();
  });

  it("reads the indicator and clamps the warning percent", () => {
    expect(usageBarShown(settings("Shown"))).toBe(true);
    expect(usageBarShown(settings("Hidden"))).toBe(false);
    expect(usageBarShown(undefined)).toBe(true);
    expect(warnPercentOf(settings("Shown", 0))).toBe(1);
    expect(warnPercentOf(settings("Shown", 120))).toBe(100);
    expect(warnPercentOf(undefined)).toBe(80);
  });

  it("lists plan harnesses installed on the host or already read", () => {
    const hosts = {
      local: [{ place: { place: "native" }, agents: ["ClaudeCode", "Codex"] }],
      hosts: [],
      prompts: [],
      adapters: [],
    } as HostsSnapshot;
    expect(usageHarnesses(hosts, "main", HOST, [])).toEqual(["ClaudeCode", "Codex"]);
    expect(usageHarnesses(hosts, "main", HOST, [shown({ fresh: usage() }, "Opencode")])).toEqual([
      "ClaudeCode",
      "Codex",
      "Opencode",
    ]);
  });

  it("builds one block per harness from the readings", () => {
    const blocks = usageBlocks([shown({ fresh: usage() })], ["ClaudeCode", "Codex"], HOST, settings("Shown"), NOW);
    expect(blocks).toHaveLength(2);
    expect(blocks[0]?.stale).toBe(false);
    expect(blocks[1]?.status).toBe("Reading…");
  });
});
