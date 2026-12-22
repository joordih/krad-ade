import { describe, expect, it } from "vitest";
import type { AcpConfigOption } from "../../../protocol/AcpConfigOption";
import type { ModelFacts } from "./models";
import {
  acpControls,
  acpEffort,
  acpEffortPicks,
  acpFacts,
  acpModeLabel,
  acpOptionLabel,
  roleOf,
  showsAsPill,
} from "./acp";

function option(change: Partial<AcpConfigOption> & Pick<AcpConfigOption, "id">): AcpConfigOption {
  return { name: change.id, description: null, category: null, current: "", choices: [], ...change };
}

const thought = option({
  id: "thought",
  category: "thought_level",
  current: "high",
  choices: ["minimal", "low", "medium", "high", "max"].map((value) => ({ value, name: value, description: null })),
});
const ultracode = option({
  id: "ultracode",
  category: "model_config",
  current: "off",
  choices: [
    { value: "on", name: "On", description: null },
    { value: "off", name: "Off", description: null },
  ],
});
const fast = option({
  id: "fast",
  category: "model_config",
  current: "off",
  choices: [
    { value: "on", name: "On", description: null },
    { value: "off", name: "Off", description: null },
  ],
});
const persona = option({ id: "agent", current: "pair" });
const flavor = option({
  id: "flavor",
  current: "plain",
  choices: [
    { value: "plain", name: "Plain", description: null },
    { value: "spicy", name: "Spicy", description: null },
  ],
});

const facts: ModelFacts = {
  harness: "Acp:antigravity",
  label: "Model",
  missing: false,
  choices: [],
  effort: null,
  efforts: [],
  defaultEffort: null,
  offersEffort: false,
  thinking: null,
  account: null,
  contextPercent: undefined,
  contextWindow: null,
};

describe("acp controls", () => {
  it("names the role of each config option", () => {
    expect(roleOf(thought)).toBe("effort");
    expect(roleOf(ultracode)).toBe("ultracode");
    expect(roleOf(fast)).toBe("fast");
    expect(roleOf(persona)).toBe("persona");
    expect(roleOf(flavor)).toBe("other");
    expect(showsAsPill(flavor)).toBe(true);
    expect(showsAsPill(thought)).toBe(false);
    expect(showsAsPill(option({ id: "empty" }))).toBe(false);
  });

  it("reads the effort levels, current level and fast switch of the agent's options", () => {
    expect(acpEffort([flavor])).toBeNull();
    const plain = acpEffort([thought]);
    expect(plain?.levels).toEqual(["minimal", "low", "medium", "high", "max"]);
    expect(plain?.current).toBe("high");
    expect(plain?.fast).toBeNull();
    const ultra = acpEffort([thought, ultracode, fast]);
    expect(ultra?.levels).toEqual(["minimal", "low", "medium", "high", "max", "ultra"]);
    expect(ultra?.current).toBe("high");
    expect(ultra?.fast).toBe(false);
    expect(acpEffort([thought, { ...ultracode, current: "on" }])?.current).toBe("ultra");
    expect(acpEffort([ultracode])?.levels).toEqual(["ultra"]);
  });

  it("turns a chosen effort into option changes, keeping Ultra on the ultracode switch", () => {
    expect(acpEffortPicks([thought], "max")).toEqual([{ option: "thought", value: "max" }]);
    expect(acpEffortPicks([thought], "high")).toEqual([]);
    expect(acpEffortPicks([thought, ultracode], "ultra")).toEqual([
      { option: "ultracode", value: "on" },
      { option: "thought", value: "max" },
    ]);
    expect(acpEffortPicks([thought, ultracode], "low")).toEqual([{ option: "thought", value: "low" }]);
    const chosen = acpEffortPicks([thought, { ...ultracode, current: "on" }], "low");
    expect(chosen).toEqual([{ option: "ultracode", value: "off" }, { option: "thought", value: "low" }]);
    expect(acpEffortPicks([thought, fast], "high")).toEqual([]);
  });

  it("lets the agent's effort take over the model's facts", () => {
    expect(acpFacts(facts, null)).toBe(facts);
    const shown = acpFacts(facts, { levels: ["low", "high"], current: "low", fast: null });
    expect(shown.effort).toBe("low");
    expect(shown.efforts).toEqual(["low", "high"]);
    expect(shown.defaultEffort).toBeNull();
    expect(shown.offersEffort).toBe(true);
  });

  it("prefers what the agent reported, falls back to the offer seed and keeps only select pills", () => {
    const modes = { current: "plan", available: [{ id: "plan", name: "Plan", description: null }] };
    const seed = { modes, options: [thought, flavor] };
    const seeded = acpControls(null, seed);
    expect(seeded.modes).toEqual(modes);
    expect(seeded.options).toEqual([flavor]);
    expect(seeded.effort?.current).toBe("high");
    const shown = acpControls(
      {
        modes: { current: "act", available: [{ id: "act", name: "Act", description: null }] },
        models: null,
        options: [flavor],
        reported: true,
        sign_in: null,
        status: null,
      },
      seed,
    );
    expect(shown.modes?.current).toBe("act");
    expect(shown.options).toEqual([flavor]);
    expect(shown.effort).toBeNull();
    expect(acpControls({ modes: null, models: null, options: [], reported: true, sign_in: null, status: null }, undefined).modes).toBeNull();
    expect(acpControls({ modes: null, models: null, options: [], reported: true, sign_in: null, status: null }, seed).options).toEqual([]);
    expect(acpControls({ modes: null, models: null, options: [], reported: false, sign_in: null, status: null }, seed).options).toEqual([flavor]);
  });

  it("labels the current mode and option", () => {
    expect(acpModeLabel({ current: "plan", available: [{ id: "plan", name: "Plan", description: null }] })).toBe("Plan");
    expect(acpModeLabel({ current: "odd", available: [] })).toBe("odd");
    expect(acpOptionLabel(flavor)).toBe("Plain");
    expect(acpOptionLabel({ ...flavor, current: "gone" })).toBe("gone");
  });
});
