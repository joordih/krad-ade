import type { AgentPreset } from "../protocol/AgentPreset";
import type { Automation } from "../protocol/Automation";
import type { Kraddie } from "../protocol/Kraddie";
import type { KraddieDesign } from "../protocol/KraddieDesign";
import { slugOf } from "./kraddies";

export type KraddieFile = {
  format: number;
  kraddie: Kraddie;
  automations: Automation[];
};

export type KraddieRead =
  | { ok: true; kraddie: Kraddie; automations: Automation[] }
  | { ok: false; error: string };

export const KRADDIE_FORMAT = 2;
export const KRADDIE_EXTENSION = ".kraddie";

const BODY_STYLES = new Set(["kraken", "blob", "bot", "ghost"]);
const AGENTS = new Set(["ClaudeCode", "Codex", "Opencode", "Antigravity", "CommandCode", "Gateway"]);

export function kraddieFileText(kraddie: Kraddie, automations: readonly Automation[]): string {
  const file: KraddieFile = { format: KRADDIE_FORMAT, kraddie, automations: [...automations] };
  return JSON.stringify(file, null, 2);
}

export function kraddieFileName(name: string): string {
  return `${slugOf(name) || "kraddie"}${KRADDIE_EXTENSION}`;
}

export function readKraddieFile(text: string): KraddieRead {
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return { ok: false, error: "Not a Kraddie file: it is not valid JSON" };
  }
  if (!record(parsed)) return { ok: false, error: "Not a Kraddie file: it is not an object" };
  const format = parsed.format;
  if (typeof format !== "number") return { ok: false, error: "Not a Kraddie file: it has no format" };
  if (format > KRADDIE_FORMAT) {
    return { ok: false, error: `The Kraddie file uses format ${format}, newer than this app reads (${KRADDIE_FORMAT})` };
  }
  if (!kraddie(parsed.kraddie)) return { ok: false, error: "Not a Kraddie file: its Kraddie is incomplete" };
  if (!design(parsed.kraddie.design)) return { ok: false, error: "Not a Kraddie file: its design is incomplete" };
  if (!agent(parsed.kraddie.harness)) return { ok: false, error: "The Kraddie's harness is not a coding agent" };
  const automations = parsed.automations ?? [];
  if (!Array.isArray(automations) || !automations.every(automation)) {
    return { ok: false, error: "Not a Kraddie file: its automations are incomplete" };
  }
  return { ok: true, kraddie: parsed.kraddie, automations: automations as Automation[] };
}

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function kraddie(value: unknown): value is Kraddie {
  return record(value) && typeof value.name === "string" && typeof value.switch === "string" && record(value.design);
}

function design(value: unknown): value is KraddieDesign {
  return (
    record(value) &&
    typeof value.style === "string" &&
    BODY_STYLES.has(value.style) &&
    Array.isArray(value.palette) &&
    value.palette.every((color) => typeof color === "string") &&
    Array.isArray(value.layers) &&
    record(value.moods)
  );
}

function agent(value: unknown): value is AgentPreset {
  return typeof value === "string" && (AGENTS.has(value) || value.startsWith("Acp:"));
}

function automation(value: unknown): value is Automation {
  return record(value) && typeof value.id === "number" && typeof value.name === "string" && typeof value.switch === "string";
}
