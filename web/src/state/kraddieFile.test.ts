import { describe, expect, it } from "vitest";
import { kraddieFileName, kraddieFileText, readKraddieFile } from "./kraddieFile";
import { newAutomation, newKraddie } from "./kraddies";

const kraddie = newKraddie("Nova", "ClaudeCode");
const automations = [newAutomation(1, "Nightly")];

describe("kraddie files", () => {
  it("writes and reads the desktop format", () => {
    const text = kraddieFileText(kraddie, automations);
    const parsed = JSON.parse(text) as { format: number; automations: unknown[] };
    expect(parsed.format).toBe(2);
    expect(parsed.automations).toHaveLength(1);
    const read = readKraddieFile(text);
    expect(read.ok).toBe(true);
    if (read.ok) {
      expect(read.kraddie.name).toBe("Nova");
      expect(read.automations[0]?.name).toBe("Nightly");
    }
  });

  it("rejects newer formats, broken JSON and non-agent harnesses", () => {
    expect(readKraddieFile("{")).toEqual({ ok: false, error: "Not a Kraddie file: it is not valid JSON" });
    const newer = readKraddieFile(JSON.stringify({ format: 3, kraddie, automations: [] }));
    expect(newer.ok).toBe(false);
    const shell = readKraddieFile(JSON.stringify({ format: 2, kraddie: { ...kraddie, harness: "Shell" }, automations: [] }));
    expect(shell).toEqual({ ok: false, error: "The Kraddie's harness is not a coding agent" });
    const badDesign = readKraddieFile(
      JSON.stringify({ format: 2, kraddie: { ...kraddie, design: { ...kraddie.design, style: "star" } }, automations: [] }),
    );
    expect(badDesign.ok).toBe(false);
  });

  it("names downloads after the Kraddie", () => {
    expect(kraddieFileName("Nova Lights")).toBe("nova-lights.kraddie");
    expect(kraddieFileName("!!!")).toBe("kraddie.kraddie");
  });
});
