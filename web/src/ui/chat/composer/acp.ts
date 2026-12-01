import type { AcpConfigOption } from "../../../protocol/AcpConfigOption";
import type { AcpModes } from "../../../protocol/AcpModes";
import type { AcpShown } from "../../../protocol/AcpShown";
import type { Effort } from "../../../protocol/Effort";
import type { AcpSeed } from "../../../state/acp";
import type { ModelFacts } from "./models";

export type AcpRole = "effort" | "ultracode" | "fast" | "persona" | "other";

export type AcpEffort = {
  levels: Effort[];
  current: Effort | null;
  fast: boolean | null;
};

export type AcpPick = { option: string; value: string };

export type AcpControls = {
  modes: AcpModes | null;
  options: AcpConfigOption[];
  all: AcpConfigOption[];
  effort: AcpEffort | null;
};

export const EFFORT_ORDER: readonly Effort[] = ["minimal", "low", "medium", "high", "xhigh", "max", "ultra"];

const ULTRACODE_OPTION = "ultracode";
const FAST_OPTION = "fast";
const PERSONA_OPTION = "agent";
const SWITCH_ON = "on";
const SWITCH_OFF = "off";

function isSwitch(option: AcpConfigOption): boolean {
  const values = option.choices.map((choice) => choice.value);
  return values.includes(SWITCH_ON) && values.includes(SWITCH_OFF);
}

export function acpEffortOf(value: string): Effort | undefined {
  return EFFORT_ORDER.find((effort) => effort === value);
}

export function roleOf(option: AcpConfigOption): AcpRole {
  if (option.category === "thought_level") return "effort";
  if (option.category === "model_config") {
    if (option.id === ULTRACODE_OPTION && isSwitch(option)) return "ultracode";
    if (option.id === FAST_OPTION && isSwitch(option)) return "fast";
  }
  if (option.category === null && option.id === PERSONA_OPTION) return "persona";
  return "other";
}

export function showsAsPill(option: AcpConfigOption): boolean {
  return option.choices.length > 0 && roleOf(option) === "other";
}

function isOn(option: AcpConfigOption | undefined): boolean {
  return option?.current === SWITCH_ON;
}

function levelsOf(effort: AcpConfigOption | undefined, ultracode: AcpConfigOption | undefined): Effort[] {
  const found = new Set<Effort>();
  for (const choice of effort?.choices ?? []) {
    const parsed = acpEffortOf(choice.value);
    if (parsed) found.add(parsed);
  }
  const sorted = [...found].sort((left, right) => EFFORT_ORDER.indexOf(left) - EFFORT_ORDER.indexOf(right));
  if (!ultracode) return sorted;
  return [...sorted.filter((effort) => effort !== "ultra"), "ultra"];
}

export function acpEffort(options: readonly AcpConfigOption[]): AcpEffort | null {
  const effort = options.find((option) => roleOf(option) === "effort");
  const ultracode = options.find((option) => roleOf(option) === "ultracode");
  const fast = options.find((option) => roleOf(option) === "fast");
  if (!effort && !ultracode && !fast) return null;
  const levels = levelsOf(effort, ultracode);
  return {
    levels,
    current: ultracode && isOn(ultracode) ? "ultra" : (effort ? acpEffortOf(effort.current) ?? null : null),
    fast: fast ? isOn(fast) : null,
  };
}

export function acpEffortPicks(options: readonly AcpConfigOption[], wanted: Effort): AcpPick[] {
  const effort = options.find((option) => roleOf(option) === "effort");
  const ultracode = options.find((option) => roleOf(option) === "ultracode");
  const ultra = wanted === "ultra" && ultracode !== undefined;
  const target = ultra ? "max" : wanted;
  const picks: AcpPick[] = [];
  if (ultracode && isOn(ultracode) !== ultra) {
    picks.push({ option: ultracode.id, value: ultra ? SWITCH_ON : SWITCH_OFF });
  }
  const choice = effort?.choices.find((known) => acpEffortOf(known.value) === target);
  if (effort && choice && choice.value !== effort.current) picks.push({ option: effort.id, value: choice.value });
  return picks;
}

export function acpFacts(facts: ModelFacts, effort: AcpEffort | null): ModelFacts {
  if (!effort) return facts;
  return { ...facts, effort: effort.current, efforts: effort.levels, defaultEffort: null, offersEffort: true };
}

function usableModes(modes: AcpModes | null | undefined): AcpModes | null {
  return modes && modes.available.length > 0 ? modes : null;
}

export function acpControls(shown: AcpShown | null | undefined, seed: AcpSeed | undefined): AcpControls {
  const options = shown && (shown.reported || shown.options.length > 0) ? shown.options : (seed?.options ?? []);
  const modes = shown?.reported ? usableModes(shown.modes) : (usableModes(shown?.modes) ?? usableModes(seed?.modes));
  return {
    modes,
    options: options.filter(showsAsPill),
    all: options,
    effort: acpEffort(options),
  };
}

export function acpModeLabel(modes: AcpModes): string {
  return modes.available.find((mode) => mode.id === modes.current)?.name ?? modes.current;
}

export function acpOptionLabel(option: AcpConfigOption): string {
  return option.choices.find((choice) => choice.value === option.current)?.name ?? option.current;
}
