import { describe, expect, it } from "vitest";
import type { VariantsOrder } from "../../protocol/VariantsOrder";
import {
  checkVariantWorktreesCommand,
  pickVariantCommand,
  retestVariantCommand,
  runVariantsCommand,
} from "./variants";

const order: VariantsOrder = {
  prompt: "Fix refunds",
  variants: [
    { harness: "ClaudeCode", model: null, instruction: null },
    { harness: "Codex", model: "gpt-5", instruction: "Be careful" },
  ],
  test: null,
};

describe("variant commands", () => {
  it("launches a run for a group", () => {
    expect(runVariantsCommand("main", 3, order)).toEqual({
      area: "variant",
      environment: "main",
      act: { verb: "run", group: 3, order },
    });
  });

  it("picks a winner with forced removal by default", () => {
    expect(pickVariantCommand("main", 4, 2, "apply_onto_base")).toEqual({
      area: "variant",
      environment: "main",
      act: { verb: "pick", run: 4, winner: 2, outcome: "apply_onto_base", removal: "forced" },
    });
  });

  it("retests one variant", () => {
    expect(retestVariantCommand("main", 4, 2)).toEqual({
      area: "variant",
      environment: "main",
      act: { verb: "retest", run: 4, variant: 2 },
    });
  });

  it("checks variant worktrees", () => {
    expect(checkVariantWorktreesCommand("main")).toEqual({
      area: "variant",
      environment: "main",
      act: { verb: "check_worktrees" },
    });
  });
});
