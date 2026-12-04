import { describe, expect, it } from "vitest";
import type { Spend } from "../protocol/Spend";
import type { TestVerdict } from "../protocol/TestVerdict";
import type { Variant } from "../protocol/Variant";
import type { VariantRun } from "../protocol/VariantRun";
import {
  addDraftRow,
  appEventNotice,
  canWin,
  diffFacts,
  draftProblem,
  draftRows,
  durationText,
  firstPromptLine,
  launchOrder,
  modelProblem,
  outcomeLabel,
  phaseLabel,
  pickQuestion,
  removeDraftRow,
  runForActiveGroup,
  runSubtitle,
  runTotals,
  statusLabel,
  statusTone,
  totalsText,
  variantLabel,
  verdictLabel,
} from "./variants";

function spend(cost: number, tokens = 500): Spend {
  return { cost, tokens: { input: tokens, output: 0, cache_read: 0, cache_write: 0 } };
}

function variant(
  id: number,
  status: Variant["status"],
  extra: {
    cost?: number;
    started?: number;
    finished?: number;
    worktreeGroup?: number;
    model?: string | null;
    instruction?: string | null;
    verdict?: TestVerdict;
  } = {},
): Variant {
  const common = {
    id,
    spec: {
      harness: "ClaudeCode" as const,
      model: extra.model === undefined ? null : extra.model,
      instruction: extra.instruction ?? null,
    },
    worktree:
      extra.worktreeGroup === undefined
        ? null
        : { path: `/tmp/${id}`, branch: `variant-${id}`, group: extra.worktreeGroup },
    terminal: null,
    started_at: extra.started === undefined ? null : { secs_since_epoch: extra.started, nanos_since_epoch: 0 },
    finished_at: extra.finished === undefined ? null : { secs_since_epoch: extra.finished, nanos_since_epoch: 0 },
    spent: spend(extra.cost ?? 0),
    diff: null,
    test: null,
  };
  if (status === "tested") return { ...common, status, verdict: extra.verdict ?? "passed" };
  return { ...common, status } as Variant;
}

function run(id: number, variants: Variant[], group = 3): VariantRun {
  return {
    id,
    group,
    base_root: "/repo",
    prompt: "Fix refunds\nWith tests",
    test: null,
    created_at: { secs_since_epoch: 1, nanos_since_epoch: 0 },
    variants,
    decision: null,
    announced_finished: false,
  };
}

describe("variant formatting", () => {
  it("prints seconds and padded minutes", () => {
    expect(durationText(42)).toBe("42s");
    expect(durationText(185)).toBe("3m 05s");
  });

  it("labels a variant with its harness and optional model", () => {
    expect(variantLabel(variant(1, "working"), {})).toBe("#1 Claude Code");
    expect(variantLabel(variant(2, "working", { model: "sonnet" }), {})).toBe("#2 Claude Code · sonnet");
  });

  it("describes statuses, verdicts and tones", () => {
    expect(statusLabel(variant(1, "testing"))).toBe("Running tests");
    expect(statusLabel(variant(1, "tested", { verdict: "passed" }))).toBe("Tests passed");
    expect(statusLabel(variant(1, "tested", { verdict: "failed" }))).toBe("Tests failed");
    expect(statusLabel(variant(1, "tested", { verdict: "could_not_run" }))).toBe("Tests could not run");
    expect(statusLabel(variant(1, "missing"))).toBe("Worktree missing");
    expect(statusLabel(variant(1, "chosen"))).toBe("Winner");
    expect(verdictLabel("passed")).toBe("Tests passed");
    expect(statusTone(variant(1, "chosen"))).toBe("success");
    expect(statusTone(variant(1, "tested", { verdict: "failed" }))).toBe("error");
    expect(statusTone(variant(1, "working"))).toBe("info");
    expect(statusTone(variant(1, "discarded"))).toBe("subtle");
  });

  it("knows which variants may win", () => {
    expect(canWin(variant(1, "finished"))).toBe(true);
    expect(canWin(variant(1, "tested", { verdict: "passed" }))).toBe(true);
    expect(canWin(variant(1, "working"))).toBe(false);
    expect(canWin(variant(1, "chosen"))).toBe(false);
  });

  it("formats the prompt, phase and pick question", () => {
    expect(firstPromptLine(" Fix refunds\nWith tests ")).toBe("Fix refunds");
    expect(phaseLabel(run(1, [variant(1, "working")]))).toBe("Running");
    expect(phaseLabel(run(1, [variant(1, "finished")]))).toBe("Ready to compare");
    expect(runSubtitle(run(4, [variant(1, "working")]))).toBe("Run 4 · Running · Fix refunds");
    expect(pickQuestion("#2 Claude Code")).toBe(
      "Pick #2 Claude Code as the winner? The other variants are discarded and their worktrees and branches removed.",
    );
    expect(outcomeLabel("apply_onto_base")).toBe("Apply its changes onto the base worktree");
  });
});

describe("run totals", () => {
  it("adds spend, finds the wall time and names the cheapest and fastest", () => {
    const totals = runTotals(
      run(1, [
        variant(1, "working", { cost: 0.5, started: 100 }),
        variant(2, "finished", { cost: 0.25, started: 120, finished: 260 }),
        variant(3, "tested", { cost: 0.6, started: 130, finished: 250, verdict: "passed" }),
      ]),
      300,
    );
    expect(totals).toEqual({ cost: 1.35, tokens: 1500, wall: 200, cheapest: 2, fastest: 3 });
    expect(totalsText(totals)).toBe("Total $1.35 · 1.5k tokens · wall time 3m 20s");
  });

  it("leaves wall time off when no variant has started", () => {
    expect(totalsText(runTotals(run(1, [variant(1, "launching")]), 300))).toBe("Total $0.00 · 500 tokens");
  });
});

describe("diff facts", () => {
  it("shows the first eight files and counts the rest", () => {
    const files = Array.from({ length: 10 }, (_, at) => ({ path: `src/${at}.ts`, added: 3, removed: 1 }));
    const facts = diffFacts({ files, more_files: 2, added: 30, removed: 12 });
    expect(facts.head).toBe("12 files · +30 −12");
    expect(facts.files).toHaveLength(8);
    expect(facts.files[0]).toBe("+3 −1  src/0.ts");
    expect(facts.more).toBe("4 more files");
    expect(diffFacts(null)).toEqual({ head: "No diff yet", files: [], more: undefined });
  });
});

describe("variant drafts", () => {
  it("starts with the preferred harness and one different second row", () => {
    const rows = draftRows(["ClaudeCode", "Codex"], "Codex");
    expect(rows.map((row) => row.harness)).toEqual(["Codex", "ClaudeCode"]);
    expect(draftRows([], "ClaudeCode")).toEqual([]);
    expect(draftRows(["ClaudeCode"], undefined).map((row) => row.harness)).toEqual([
      "ClaudeCode",
      "ClaudeCode",
    ]);
  });

  it("adds and removes rows only inside the limits", () => {
    const two = draftRows(["ClaudeCode", "Codex"], undefined);
    const three = addDraftRow(two, "Opencode");
    expect(three).toHaveLength(3);
    const four = addDraftRow(three, "Gateway");
    expect(four).toHaveLength(4);
    expect(addDraftRow(four, "Codex")).toHaveLength(4);
    expect(addDraftRow(two, undefined)).toEqual(two);
    expect(removeDraftRow(two, 0)).toEqual(two);
    expect(removeDraftRow(three, 1).map((row) => row.harness)).toEqual(["ClaudeCode", "Opencode"]);
  });

  it("validates model characters and the order", () => {
    expect(modelProblem("")).toBeUndefined();
    expect(modelProblem(" openai/gpt-5.2:high ")).toBeUndefined();
    expect(modelProblem("bad model!")).toBe("That model name has characters a model id cannot have");
    const rows = draftRows(["ClaudeCode", "Codex"], undefined);
    expect(draftProblem("  ", rows)).toBe("Write the task every variant works on");
    expect(draftProblem("Fix", rows)).toBeUndefined();
  });

  it("builds a trimmed launch order", () => {
    const order = launchOrder("  Fix refunds  ", [
      { harness: "ClaudeCode", model: " sonnet ", instruction: " Be careful " },
      { harness: "Codex", model: " ", instruction: "  " },
    ], undefined);
    expect(order).toEqual({
      prompt: "Fix refunds",
      variants: [
        { harness: "ClaudeCode", model: "sonnet", instruction: "Be careful" },
        { harness: "Codex", model: null, instruction: null },
      ],
      test: null,
    });
  });
});

describe("variant events and runs", () => {
  it("announces finished runs and chosen winners", () => {
    const known = run(4, [variant(2, "chosen")]);
    expect(appEventNotice({ kind: "variants_finished", run: 4 }, [known], {})).toEqual({
      level: "success",
      text: "Variants of run 4 are ready to compare",
    });
    expect(
      appEventNotice({ kind: "variant_winner_chosen", run: 4, variant: 2, outcome: "keep_worktree" }, [known], {}),
    ).toEqual({ level: "success", text: "#2 Claude Code kept as its session" });
    expect(
      appEventNotice({ kind: "variant_winner_chosen", run: 4, variant: 7, outcome: "apply_onto_base" }, [known], {}),
    ).toEqual({ level: "success", text: "#7 applied onto the base worktree; review and commit it there" });
    expect(
      appEventNotice({ kind: "variant_winner_chosen", run: 9, variant: 2, outcome: "keep_worktree" }, [known], {}),
    ).toBeUndefined();
  });

  it("prefers a run owning a worktree in the active group", () => {
    const other = run(1, [variant(1, "working", { worktreeGroup: 5 })]);
    const newer = run(2, [variant(1, "working", { worktreeGroup: 6 })]);
    expect(runForActiveGroup([other, newer], 5)).toBe(other);
    expect(runForActiveGroup([other, newer], 3)).toBe(newer);
    expect(runForActiveGroup([other, newer], 9)).toBeUndefined();
  });
});
