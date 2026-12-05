import type { AgentPreset } from "../protocol/AgentPreset";
import type { Automation } from "../protocol/Automation";
import type { AutomationKey } from "../protocol/AutomationKey";
import type { AutomationState } from "../protocol/AutomationState";
import type { BodyStyle } from "../protocol/BodyStyle";
import type { KraddieAnimation } from "../protocol/KraddieAnimation";
import type { DigestBook } from "../protocol/DigestBook";
import type { Kraddie } from "../protocol/Kraddie";
import type { KraddieCompass } from "../protocol/KraddieCompass";
import type { KraddieDesign } from "../protocol/KraddieDesign";
import type { KraddieId } from "../protocol/KraddieId";
import type { KraddieRun } from "../protocol/KraddieRun";
import type { KraddieSettings } from "../protocol/KraddieSettings";
import type { KraddieState } from "../protocol/KraddieState";
import type { MemoryOwner } from "../protocol/MemoryOwner";
import type { RuntimeView } from "./runtimeView";
import { groupsOf, type SessionItem } from "./sessions";
import type { AppState } from "./store";

export {
  countdown,
  cuesSummary,
  elapsedLabel,
  nextRunAt,
  outcomeLabel,
  scheduleSentence,
  timeOf,
  triggerSentence,
} from "./kraddieWording";

export type KraddieGroup = {
  id: KraddieId;
  name: string;
  sessions: SessionItem[];
};

export type AutomationEntry = {
  key: AutomationKey;
  kraddie: KraddieState;
  state: AutomationState;
};

export type KraddieMoodName = "idle" | "working" | "waiting" | "done" | "error";

export const MAX_KRADDIE_NAME_CHARS = 40;
export const MAX_COMPASS_CHARS = 20_000;
export const MAX_MEMORY_LINES = 200;
export const MAX_MEMORY_LINE_CHARS = 300;
export const MAX_PALETTE_COLORS = 12;

export const BODY_STYLES: ReadonlyArray<{ id: BodyStyle; label: string }> = [
  { id: "kraken", label: "Kraken" },
  { id: "blob", label: "Blob" },
  { id: "bot", label: "Bot" },
  { id: "ghost", label: "Ghost" },
];

export const DEFAULT_COMPASS =
  "# Compass\n\nPoint me the right way. A few lines go a long way:\n\n- what matters most in this project\n- what I should leave alone\n- how you like to hear back from me\n";

const EMPTY_ROW = ".".repeat(24);
const EMPTY_GRID = Array.from({ length: 24 }, () => EMPTY_ROW);

export function kraddieKey(state: KraddieState): string {
  return state.key ?? state.kraddie.name;
}

export function kraddieStates(view: RuntimeView | undefined): KraddieState[] {
  return view?.snapshot?.kraddies.kraddies ?? [];
}

export function kraddieById(view: RuntimeView | undefined, id: KraddieId | null | undefined): KraddieState | undefined {
  if (!id) return undefined;
  return kraddieStates(view).find((state) => kraddieKey(state) === id);
}

export function memoryOwnerKey(owner: MemoryOwner): string {
  return owner === "ordinary" ? "ordinary" : `kraddie:${owner.kraddie}`;
}

export function digestsOf(view: RuntimeView | undefined, owner: MemoryOwner): DigestBook {
  return view?.snapshot?.kraddies.digests.find((owned) => memoryOwnerKey(owned.owner) === memoryOwnerKey(owner))?.book ?? [];
}

export function automationEntries(view: RuntimeView | undefined): AutomationEntry[] {
  return kraddieStates(view).flatMap((kraddie) =>
    kraddie.automations.map((state) => ({
      key: { kraddie: kraddieKey(kraddie), automation: state.automation.id },
      kraddie,
      state,
    })),
  );
}

export function automationOf(view: RuntimeView | undefined, key: AutomationKey): AutomationEntry | undefined {
  return automationEntries(view).find(
    (entry) => entry.key.kraddie === key.kraddie && entry.key.automation === key.automation,
  );
}

export function latestRun(kraddie: KraddieState | AutomationState): KraddieRun | undefined {
  const runs = "automations" in kraddie ? kraddie.check_ins.runs : kraddie.history.runs;
  return runs[runs.length - 1];
}

export function moodOf(kraddie: KraddieState): KraddieMoodName {
  const outcome = latestRun(kraddie)?.outcome.kind;
  if (outcome === "starting" || outcome === "working") return "working";
  if (outcome === "needs_you") return "waiting";
  if (outcome === "finished") return "done";
  if (outcome === "failed" || outcome === "interrupted") return "error";
  return "idle";
}

export const MOOD_LINE: Record<KraddieMoodName, string> = {
  idle: "Napping between jobs",
  working: "Busy at work",
  waiting: "Needs a word from you",
  done: "Wrapped up and pleased about it",
  error: "Tripped over something",
};

export function isAwake(kraddie: KraddieState): boolean {
  return kraddie.kraddie.switch === "on";
}

export function runCount(kraddie: KraddieState): number {
  return kraddie.check_ins.runs.length + kraddie.automations.reduce((sum, entry) => sum + entry.history.runs.length, 0);
}

export function kraddieTally(entries: readonly AutomationEntry[]): { onDuty: number; resting: number; running: number } {
  return entries.reduce(
    (tally, entry) => {
      const on = entry.state.automation.switch === "on" && isAwake(entry.kraddie);
      tally[on ? "onDuty" : "resting"] += 1;
      if (isLive(latestRun(entry.state))) tally.running += 1;
      return tally;
    },
    { onDuty: 0, resting: 0, running: 0 },
  );
}

export function isLive(run: KraddieRun | undefined): boolean {
  const kind = run?.outcome.kind;
  return kind === "starting" || kind === "working" || kind === "needs_you";
}

export function kraddieSessions(state: AppState, id: KraddieId): SessionItem[] {
  const found = new Map<string, SessionItem>();
  for (const runtime of Object.keys(state.views)) {
    for (const environment of state.views[runtime]?.environments ?? []) {
      for (const group of groupsOf(state, environment.name)) {
        for (const item of group.sessions) {
          if (item.session.memory?.kraddie !== id) continue;
          found.set(`${item.runtime}/${item.environment}/${item.session.id}`, item);
        }
      }
    }
  }
  return [...found.values()];
}

export function slugOf(text: string): string {
  return text
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, MAX_KRADDIE_NAME_CHARS);
}

export function kraddieNameError(name: string): string | undefined {
  const trimmed = name.trim();
  if (!trimmed) return "A Kraddie needs a name";
  if (trimmed.length > MAX_KRADDIE_NAME_CHARS) {
    return `A Kraddie's name has at most ${MAX_KRADDIE_NAME_CHARS} characters`;
  }
  if (!slugOf(trimmed)) return "A Kraddie's name needs a letter or a digit";
  return undefined;
}

export function nameTaken(view: RuntimeView | undefined, name: string, replaced?: KraddieId | null): boolean {
  const id = slugOf(name);
  return kraddieStates(view).some((state) => kraddieKey(state) === id && kraddieKey(state) !== replaced);
}

export function compassError(compass: KraddieCompass): string | undefined {
  return compass.length > MAX_COMPASS_CHARS ? "That compass is longer than it can carry" : undefined;
}

export function memoryLineError(text: string, count: number): string | undefined {
  if (!text.trim()) return "A keepsake needs something written on it";
  if (text.length > MAX_MEMORY_LINE_CHARS) return `A keepsake holds at most ${MAX_MEMORY_LINE_CHARS} characters`;
  if (count >= MAX_MEMORY_LINES) return `No room for another keepsake (${MAX_MEMORY_LINES} kept)`;
  return undefined;
}

export function memoryMeter(count: number): string {
  return `${count} of ${MAX_MEMORY_LINES} kept`;
}

export function emptyGrid(): string[] {
  return [...EMPTY_GRID];
}

export function defaultSettings(): KraddieSettings {
  return {
    effort: null,
    permissions: null,
    projects: [],
    sessions: { sidebar: "on", folder: "off" },
    session_model: null,
    rounds: { switch: "off", after: "thirty_minutes" },
    reads: [],
    digests: "automatic",
  };
}

export function defaultDesign(): KraddieDesign {
  const grid = () => emptyGrid();
  const look = () => ({ expression: grid(), animation: "still" as const });
  return {
    style: "kraken",
    palette: ["#1d1b2e", "#976bff", "#6a44d6", "#f4f4f8", "#ff8fab", "#ffd166", "#ef476f"],
    layers: [{ name: "Body", shown: "on", pixels: grid() }],
    moods: { idle: look(), working: look(), waiting: look(), done: look(), error: look() },
  };
}

export function restyleDesign(design: KraddieDesign, style: BodyStyle): KraddieDesign {
  return { ...design, style };
}

export function animateMood(design: KraddieDesign, mood: KraddieMoodName, animation: KraddieAnimation): KraddieDesign {
  return { ...design, moods: { ...design.moods, [mood]: { ...design.moods[mood], animation } } };
}

export function toggleDesignLayer(design: KraddieDesign, index: number, shown: boolean): KraddieDesign {
  if (index < 0 || index >= design.layers.length) return design;
  const layers = design.layers.map((layer, at) =>
    at === index ? { ...layer, shown: shown ? ("on" as const) : ("off" as const) } : layer,
  );
  return { ...design, layers };
}

export function recolorDesign(design: KraddieDesign, index: number, color: string): KraddieDesign {
  if (index < 0 || index >= design.palette.length) return design;
  return { ...design, palette: design.palette.map((known, at) => (at === index ? color : known)) };
}

export function addDesignColor(design: KraddieDesign, color = "#976bff"): KraddieDesign {
  if (design.palette.length >= MAX_PALETTE_COLORS) return design;
  return { ...design, palette: [...design.palette, color] };
}

export function removeDesignColor(design: KraddieDesign, index: number): KraddieDesign {
  if (design.palette.length <= 1 || index < 0 || index >= design.palette.length) return design;
  return { ...design, palette: design.palette.filter((_, at) => at !== index) };
}

export function newKraddie(name: string, harness: AgentPreset): Kraddie {
  return {
    name: name.trim(),
    design: defaultDesign(),
    harness,
    model: null,
    workspace: null,
    switch: "on",
    settings: defaultSettings(),
  };
}

export function newAutomation(id: number, name: string): Automation {
  return {
    id,
    name,
    switch: "on",
    triggers: [],
    instructions: "",
    harness: null,
    model: null,
    effort: null,
    permission_mode: null,
    session: { working_copy: "this_repo", conversation: "start_fresh", group: null },
    catch_up: "off",
  };
}

export function nextAutomationId(kraddie: KraddieState): number {
  return kraddie.automations.reduce((max, entry) => Math.max(max, entry.automation.id), 0) + 1;
}

export function kraddieStateOf(
  view: RuntimeView | undefined,
  id: KraddieId | null | undefined,
): KraddieState | undefined {
  if (!id) return undefined;
  return view?.snapshot?.kraddies.kraddies.find((state) => kraddieKey(state) === id);
}

function kraddieOf(state: AppState, item: SessionItem): KraddieState | undefined {
  return kraddieStateOf(state.views[item.runtime], item.session.memory?.kraddie);
}

export function kraddieSessionHidden(state: AppState, item: SessionItem): boolean {
  const kraddie = kraddieOf(state, item);
  return kraddie?.kraddie.settings?.sessions.sidebar === "off";
}

export function kraddieGroups(state: AppState, environment: string): KraddieGroup[] {
  const groups = new Map<string, KraddieGroup>();
  for (const group of groupsOf(state, environment)) {
    for (const item of group.sessions) {
      const kraddie = kraddieOf(state, item);
      if (!kraddie || kraddie.kraddie.settings?.sessions.folder !== "on") continue;
      const id = kraddieKey(kraddie);
      const known = groups.get(id);
      if (known) {
        known.sessions.push(item);
      } else {
        groups.set(id, { id, name: kraddie.kraddie.name, sessions: [item] });
      }
    }
  }
  return [...groups.values()];
}
