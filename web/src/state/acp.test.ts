import { describe, expect, it } from "vitest";
import type { AcpConfigOption } from "../protocol/AcpConfigOption";
import { acpAgent, acpSeedKey, seedFor, seedOf, withSeed } from "./acp";

const host = { kind: "local" } as const;
const other = { kind: "ssh", destination: "box" } as const;

const option: AcpConfigOption = {
  id: "mode",
  name: "Mode",
  description: null,
  category: "mode",
  current: "fast",
  choices: [{ value: "fast", name: "Fast", description: null }],
};

describe("ACP seeds", () => {
  it("keys seeds by host and agent so two machines keep their own offers", () => {
    expect(acpSeedKey(host, "antigravity")).not.toBe(acpSeedKey(other, "antigravity"));
    const seeds = withSeed({}, host, "antigravity", { modes: null, options: [option] });
    expect(seedFor(seeds, host, "Acp:antigravity")?.options).toEqual([option]);
    expect(seedFor(seeds, other, "Acp:antigravity")).toBeUndefined();
    expect(seedFor(seeds, host, "ClaudeCode")).toBeUndefined();
    expect(seedFor(seeds, undefined, "Acp:antigravity")).toBeUndefined();
  });

  it("takes the modes and options of an offered listing", () => {
    const modes = { current: "plan", available: [{ id: "plan", name: "Plan", description: null }] };
    expect(seedOf({ models: [], modes, options: [option] })).toEqual({ modes, options: [option] });
    expect(seedOf({ models: [], options: [] })).toEqual({ modes: null, options: [] });
  });

  it("names the ACP agent of a harness", () => {
    expect(acpAgent("Acp:antigravity")).toBe("antigravity");
    expect(acpAgent("Codex")).toBeUndefined();
    expect(acpAgent(undefined)).toBeUndefined();
  });
});
