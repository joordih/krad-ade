import { describe, expect, it } from "vitest";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { KraddieOutcome } from "../protocol/KraddieOutcome";
import type { KraddieRun } from "../protocol/KraddieRun";
import type { KraddieState } from "../protocol/KraddieState";
import type { Session } from "../protocol/Session";
import { EMPTY_VIEW, type RuntimeView } from "./runtimeView";
import {
  automationEntries,
  compassError,
  countdown,
  cuesSummary,
  digestsOf,
  elapsedLabel,
  kraddieGroups,
  kraddieKey,
  kraddieSessionHidden,
  kraddieTally,
  MAX_COMPASS_CHARS,
  memoryLineError,
  moodOf,
  newAutomation,
  newKraddie,
  nameTaken,
  nextRunAt,
  outcomeLabel,
  scheduleSentence,
  slugOf,
  triggerSentence,
} from "./kraddies";
import type { AppState } from "./store";

const tabs: Session["tabs"] = {
  tabs: [{ id: 1, name: "Chat", arrangement: "Max", tiles: [{ id: 1, share: 1 }], main_ratio: 1 }],
  active: 1,
  next_tab: 2,
};

function kraddie(sidebar: "on" | "off", folder: "on" | "off"): KraddieState {
  return {
    key: "kraddie",
    kraddie: {
      name: "Kraddie",
      design: {} as KraddieState["kraddie"]["design"],
      harness: "ClaudeCode",
      switch: "on",
      settings: { sessions: { sidebar, folder } } as KraddieState["kraddie"]["settings"],
    },
    automations: [],
    check_ins: { runs: [] },
    mind: {} as KraddieState["mind"],
    activity: { days: {} },
  };
}

function stateWith(session: KraddieState, kraddieId: string): { state: AppState; session: Session } {
  const stored: Session = {
    id: 1,
    group: 1,
    name: "Refunds",
    tabs,
    panes: { panes: [], root: { pane: 0 }, next_id: 1 },
    last_chat: null,
    memory: { kraddie: kraddieId, mentions: [] },
  };
  const environment = {
    name: "main",
    nodes: [{ id: 1, title: "chat", state: "Idle", text_scale: 1, kind: "Chat" }],
    meta: {},
    next_id: 2,
    title: null,
    groups: [{ id: 1, name: "repo", root: "/repo" }],
    sessions: [stored],
  } as unknown as EnvironmentData;
  const view: RuntimeView = {
    ...EMPTY_VIEW,
    snapshot: { kraddies: { kraddies: [session] } } as unknown as RuntimeView["snapshot"],
    environments: [environment],
  };
  return { state: { status: { status: "closed" }, views: { local: view } }, session: stored };
}

describe("kraddie sessions", () => {
  it("lists a Kraddie's session under it when its folder is on", () => {
    const { state, session } = stateWith(kraddie("on", "on"), "kraddie");
    expect(kraddieGroups(state, "main")).toHaveLength(1);
    expect(kraddieGroups(state, "main")[0]?.sessions[0]?.session.id).toBe(session.id);
    expect(kraddieSessionHidden(state, kraddieGroups(state, "main")[0]!.sessions[0]!)).toBe(false);
  });

  it("keeps the folder closed and hides the session when the Kraddie says so", () => {
    const { state, session } = stateWith(kraddie("off", "off"), "kraddie");
    expect(kraddieGroups(state, "main")).toHaveLength(0);
    const item = { runtime: "local", environment: "main", session, nodes: [], state: "Idle" as const, cloud: false };
    expect(kraddieSessionHidden(state, item)).toBe(true);
  });

  it("leaves a session that no Kraddie owns alone", () => {
    const { state, session } = stateWith(kraddie("off", "on"), "missing");
    expect(kraddieGroups(state, "main")).toHaveLength(0);
    const item = { runtime: "local", environment: "main", session, nodes: [], state: "Idle" as const, cloud: false };
    expect(kraddieSessionHidden(state, item)).toBe(false);
  });
});

function run(kind: KraddieOutcome["kind"], secs = 100): KraddieRun {
  return {
    id: secs,
    started: { secs_since_epoch: secs, nanos_since_epoch: 0 },
    wake: { kind: "manual" },
    outcome: { kind } as KraddieOutcome,
  };
}

function richKraddie(): KraddieState {
  return {
    key: "fable",
    kraddie: {
      name: "Fable",
      design: {} as KraddieState["kraddie"]["design"],
      harness: "ClaudeCode",
      model: null,
      workspace: null,
      switch: "on",
      settings: {
        effort: null,
        permissions: null,
        projects: [],
        sessions: { sidebar: "on", folder: "off" },
        session_model: null,
        rounds: { switch: "off", after: "thirty_minutes" },
        reads: ["sable"],
        digests: "automatic",
      },
    },
    automations: [
      {
        automation: newAutomation(2, "Nightly sweep"),
        history: { runs: [run("finished", 7200)] },
      },
    ],
    check_ins: { runs: [run("failed", 60)] },
    mind: { compass: "# Compass", memory: { lines: ["Keep refunds honest"] } },
    activity: { days: {} },
  };
}

function viewWith(kraddie: KraddieState, digests: RuntimeView["snapshot"] extends undefined ? never : NonNullable<RuntimeView["snapshot"]>["kraddies"]["digests"] = []): RuntimeView {
  return {
    ...EMPTY_VIEW,
    snapshot: { kraddies: { kraddies: [kraddie], digests } } as unknown as NonNullable<RuntimeView["snapshot"]>,
  };
}

describe("Kraddie wording", () => {
  it("writes a schedule as a sentence", () => {
    expect(scheduleSentence({ kind: "every", minutes: 1 })).toBe("Every minute");
    expect(scheduleSentence({ kind: "every", minutes: 60 })).toBe("Every hour");
    expect(scheduleSentence({ kind: "every", minutes: 120 })).toBe("Every 2 hours");
    expect(scheduleSentence({ kind: "every", minutes: 30 })).toBe("Every 30 minutes");
    expect(scheduleSentence({ kind: "at", time: "08:30", days: ["mon", "tue", "wed", "thu", "fri"] })).toBe("Weekdays at 08:30");
    expect(scheduleSentence({ kind: "at", time: "08:30", days: ["mon"] })).toBe("Mondays at 08:30");
    expect(scheduleSentence({ kind: "at", time: "10:00", days: ["sat", "sun"] })).toBe("Weekends at 10:00");
  });

  it("summarizes cues and outcomes", () => {
    expect(cuesSummary([])).toBe("Only when you ask");
    expect(triggerSentence({ kind: "app", event: "git_changed" })).toBe("When files in the repository change");
    expect(triggerSentence({ kind: "code_host", host: "Github", event: "ci_failed" })).toBe(
      "When GitHub checks turn red",
    );
    expect(cuesSummary([{ kind: "manual" }, { kind: "app", event: "agent_finished" }])).toBe(
      "Only when you ask +1 more",
    );
    expect(outcomeLabel(undefined)).toBe("Not run yet");
    expect(outcomeLabel({ kind: "failed", reason: "Boom" })).toBe("Boom");
    expect(outcomeLabel({ kind: "refused", refusal: "at_capacity" })).toBe("Skipped: too many runs at once");
    expect(outcomeLabel({ kind: "needs_you" })).toBe("Needs you");
  });

  it("counts down and ages", () => {
    const now = new Date(2026, 0, 5, 9, 0, 0);
    expect(countdown(undefined, now)).toBe("waits for its cue");
    expect(countdown(new Date(now.getTime() + 30_000), now)).toBe("in 30s");
    expect(countdown(new Date(now.getTime() + 90_000), now)).toBe("in 1m 30s");
    expect(countdown(new Date(now.getTime() + 7_200_000), now)).toBe("in 2h 00m");
    expect(countdown(new Date(now.getTime() + 90_000_000), now)).toBe("in 1d 1h");
    expect(elapsedLabel(new Date(now.getTime() - 30_000), now)).toBe("just now");
    expect(elapsedLabel(new Date(now.getTime() - 120_000), now)).toBe("2m ago");
    expect(elapsedLabel(new Date(now.getTime() - 7_200_000), now)).toBe("2h ago");
    expect(elapsedLabel(new Date(now.getTime() - 90_000_000), now)).toBe("1d ago");
  });

  it("finds the next run of its schedule", () => {
    const now = new Date(2026, 0, 5, 9, 0, 0);
    const next = nextRunAt([{ kind: "schedule", schedule: { kind: "at", time: "10:00", days: ["mon"] } }], now);
    expect(next?.getHours()).toBe(10);
    expect(next?.getDay()).toBe(1);
    expect(nextRunAt([], now)).toBeUndefined();
  });
});

describe("Kraddie mood and tallies", () => {
  it("reads the latest check-in", () => {
    const kraddie = richKraddie();
    expect(moodOf(kraddie)).toBe("error");
    kraddie.check_ins.runs = [run("needs_you")];
    expect(moodOf(kraddie)).toBe("waiting");
    kraddie.check_ins.runs = [];
    expect(moodOf(kraddie)).toBe("idle");
  });

  it("flattens automations and counts duty", () => {
    const kraddie = richKraddie();
    const entries = automationEntries(viewWith(kraddie));
    expect(entries.map((entry) => entry.key)).toEqual([{ kraddie: "fable", automation: 2 }]);
    expect(kraddieTally(entries)).toEqual({ onDuty: 1, resting: 0, running: 0 });
    kraddie.automations[0]!.automation.switch = "off";
    expect(kraddieTally(automationEntries(viewWith(kraddie)))).toEqual({ onDuty: 0, resting: 1, running: 0 });
  });
});

describe("Kraddie digests", () => {
  it("finds a Kraddie's book and the ordinary one", () => {
    const book = [
      {
        id: 1,
        chat: { environment: "main", session: 1, terminal: 2, title: "Refunds" },
        written: { secs_since_epoch: 10, nanos_since_epoch: 0 },
        facts: ["Refunds fail on Safari"],
        covered: 3,
        author: "harness" as const,
      },
    ];
    const view = viewWith(richKraddie(), [
      { owner: { kraddie: "fable" }, book },
      { owner: "ordinary", book: [] },
    ]);
    expect(digestsOf(view, { kraddie: "fable" })).toEqual(book);
    expect(digestsOf(view, "ordinary")).toEqual([]);
    expect(digestsOf(view, { kraddie: "missing" })).toEqual([]);
  });
});

describe("Kraddie defaults and names", () => {
  it("slugs names and rejects empty or letterless ones", () => {
    expect(slugOf("Añadir Canción")).toBe("anadir-cancion");
    expect(slugOf("  Refunds! ")).toBe("refunds");
    expect(nameTaken(viewWith(richKraddie()), "Fable")).toBe(true);
    expect(nameTaken(viewWith(richKraddie()), "Sable")).toBe(false);
    expect(compassError("x".repeat(MAX_COMPASS_CHARS))).toBeUndefined();
    expect(compassError("x".repeat(MAX_COMPASS_CHARS + 1))).toBeDefined();
    expect(memoryLineError("", 0)).toBeDefined();
    expect(memoryLineError("keep", 200)).toBeDefined();
    expect(kraddieKey(richKraddie())).toBe("fable");
  });

  it("builds a new Kraddie and automation with valid defaults", () => {
    const kraddie = newKraddie("Fable", "ClaudeCode");
    expect(kraddie.name).toBe("Fable");
    expect(kraddie.switch).toBe("on");
    expect(kraddie.design.palette.length).toBeGreaterThan(0);
    expect(kraddie.design.layers[0]?.pixels).toHaveLength(24);
    expect(kraddie.settings?.digests).toBe("automatic");
    expect(newAutomation(1, "Sweep").session.working_copy).toBe("this_repo");
  });
});
