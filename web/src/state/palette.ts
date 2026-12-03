import type { TerminalNode } from "../protocol/TerminalNode";
import type { RuntimeKey } from "./runtimes";
import { environmentNames, groupsOf, placedSession, sessionNodes, type SessionPlace } from "./sessions";
import type { AppState } from "./store";

export const PALETTE_SECTIONS = ["commands", "sessions", "tabs"] as const;

export type PaletteSection = (typeof PALETTE_SECTIONS)[number];

export const SECTION_LABEL: Record<PaletteSection, string> = {
  commands: "Commands",
  sessions: "Sessions",
  tabs: "Open Tabs",
};

export type PaletteCommand =
  | "new-session"
  | "next-attention"
  | "toggle-panel"
  | "review"
  | "archive"
  | "notes"
  | "toggle-usage"
  | "harness-health"
  | "cloud"
  | "variants"
  | "kraddies"
  | "settings";

export type PaletteAction =
  | { kind: "command"; command: PaletteCommand }
  | { kind: "session"; runtime: RuntimeKey; environment: string; session: number }
  | { kind: "tab"; runtime: RuntimeKey; environment: string; session: number; terminal: number };

export type PaletteEntry = {
  id: string;
  section: PaletteSection;
  title: string;
  subtitle?: string;
  icon: string;
  hint?: string;
  keywords?: readonly string[];
  action: PaletteAction;
};

export type PaletteGroup = { section: PaletteSection; label: string; items: PaletteEntry[] };

const SUBSTRING_BASE = 1000;
const PREFIX_BONUS = 400;
const WORD_BONUS = 200;
const FUZZY_CHAR = 12;
const FUZZY_CONSECUTIVE = 14;
const FUZZY_WORD = 8;
const SUBTITLE_WEIGHT = 0.7;
const KEYWORD_WEIGHT = 0.6;

function isWordStart(text: string, index: number): boolean {
  return index === 0 || /[\s\-_/.:]/.test(text[index - 1] ?? "");
}

function substringScore(text: string, query: string): number | undefined {
  const at = text.indexOf(query);
  if (at < 0) return undefined;
  const word = at > 0 && isWordStart(text, at) ? WORD_BONUS : 0;
  return SUBSTRING_BASE + (at === 0 ? PREFIX_BONUS : 0) + word - Math.min(at, 99);
}

function subsequenceScore(text: string, query: string): number | undefined {
  let score = 0;
  let from = 0;
  let previous = -2;
  for (const char of query) {
    const at = text.indexOf(char, from);
    if (at < 0) return undefined;
    score += FUZZY_CHAR;
    if (previous === at - 1) score += FUZZY_CONSECUTIVE;
    if (isWordStart(text, at)) score += FUZZY_WORD;
    from = at + 1;
    previous = at;
  }
  return score;
}

function textScore(text: string, query: string): number | undefined {
  const lower = text.toLowerCase();
  return substringScore(lower, query) ?? subsequenceScore(lower, query);
}

export function entryScore(entry: PaletteEntry, query: string): number | undefined {
  const needle = query.trim().toLowerCase();
  if (!needle) return 0;
  let best: number | undefined;
  const consider = (score: number | undefined, weight: number) => {
    if (score === undefined) return;
    const weighted = score * weight;
    if (best === undefined || weighted > best) best = weighted;
  };
  consider(textScore(entry.title, needle), 1);
  if (entry.subtitle) consider(textScore(entry.subtitle, needle), SUBTITLE_WEIGHT);
  for (const keyword of entry.keywords ?? []) consider(textScore(keyword, needle), KEYWORD_WEIGHT);
  return best;
}

export function filterEntries(entries: readonly PaletteEntry[], query: string): PaletteEntry[] {
  const ranked: Array<{ entry: PaletteEntry; score: number; index: number }> = [];
  entries.forEach((entry, index) => {
    const score = entryScore(entry, query);
    if (score !== undefined) ranked.push({ entry, score, index });
  });
  ranked.sort((left, right) => right.score - left.score || left.index - right.index);
  return ranked.map(({ entry }) => entry);
}

export function groupEntries(entries: readonly PaletteEntry[], query: string): PaletteGroup[] {
  const groups: PaletteGroup[] = [];
  for (const section of PALETTE_SECTIONS) {
    const items = filterEntries(
      entries.filter((entry) => entry.section === section),
      query,
    );
    if (items.length > 0) groups.push({ section, label: SECTION_LABEL[section], items });
  }
  return groups;
}

export function paletteRows(groups: readonly PaletteGroup[]): PaletteEntry[] {
  return groups.flatMap((group) => group.items);
}

export function activeEntry(groups: readonly PaletteGroup[], active: number): PaletteEntry | undefined {
  return paletteRows(groups)[active];
}

export type PaletteState = { query: string; active: number };

export const EMPTY_PALETTE_STATE: PaletteState = { query: "", active: 0 };

export function resetPalette(): PaletteState {
  return { ...EMPTY_PALETTE_STATE };
}

export function typed(_state: PaletteState, query: string): PaletteState {
  return { query, active: 0 };
}

function wrapped(value: number, count: number): number {
  if (count <= 0) return 0;
  return ((value % count) + count) % count;
}

export function moved(state: PaletteState, delta: number, count: number): PaletteState {
  return { ...state, active: wrapped(state.active + delta, count) };
}

export function clamped(state: PaletteState, count: number): PaletteState {
  if (count <= 0) return { ...state, active: 0 };
  return { ...state, active: Math.min(state.active, count - 1) };
}

const COMMANDS: ReadonlyArray<{ command: PaletteCommand; title: string; icon: string; keywords: readonly string[] }> = [
  { command: "new-session", title: "New session", icon: "add-01", keywords: ["chat", "agent", "terminal", "create"] },
  { command: "next-attention", title: "Next agent waiting for you", icon: "notification-01", keywords: ["attention", "waiting", "jump", "inbox"] },
  { command: "toggle-panel", title: "Toggle files panel", icon: "sidebar-right", keywords: ["files", "explorer", "changes", "panel"] },
  { command: "review", title: "Review merge requests", icon: "git-pull-request", keywords: ["review", "pull", "merge", "github", "gitlab", "approve"] },
  { command: "archive", title: "Open the group's Archive…", icon: "book-open-01", keywords: ["archive", "closed", "sessions", "chats", "reopen", "restore"] },
  { command: "notes", title: "Open the group's Notes…", icon: "note-01", keywords: ["notes", "vault", "markdown", "docs", "documentation"] },
  { command: "toggle-usage", title: "Toggle usage bar", icon: "layout-bottom", keywords: ["usage", "plan", "limits", "subscription", "quota"] },
  { command: "harness-health", title: "Harness health", icon: "checkmark-circle-02", keywords: ["agents", "harness", "installed", "version", "sign in", "setup"] },
  { command: "cloud", title: "Cloud runners and sessions", icon: "cloud", keywords: ["cloud", "runner", "session", "remote", "ssh", "sign-in"] },
  { command: "variants", title: "Compare variants", icon: "workflow-square-10", keywords: ["variants", "compare", "agents", "worktree", "winner"] },
  { command: "kraddies", title: "Kraddies and automations", icon: "kraddie", keywords: ["kraddies", "automations", "routines", "memory", "keepsakes", "schedules"] },
  { command: "settings", title: "Settings", icon: "settings-02", keywords: ["settings", "preferences", "appearance", "theme", "admin"] },
];

export function commandEntries(hints: Partial<Record<PaletteCommand, string>> = {}): PaletteEntry[] {
  return COMMANDS.map(({ command, title, icon, keywords }) => ({
    id: `command/${command}`,
    section: "commands",
    title,
    icon,
    hint: hints[command],
    keywords,
    action: { kind: "command", command },
  }));
}

export function sessionEntries(state: AppState): PaletteEntry[] {
  const entries: PaletteEntry[] = [];
  for (const environment of environmentNames(state)) {
    for (const group of groupsOf(state, environment)) {
      for (const item of group.sessions) {
        const groupName = group.group?.name;
        const place = [groupName, item.environment, item.cloud ? "Cloud" : undefined].filter(Boolean).join(" · ");
        entries.push({
          id: `session/${item.runtime}/${item.environment}/${item.session.id}`,
          section: "sessions",
          title: item.session.name.trim() || `Session ${item.session.id}`,
          subtitle: place,
          icon: "layers-01",
          keywords: [item.environment, groupName ?? "", item.runtime, item.cloud ? "cloud" : "local"],
          action: { kind: "session", runtime: item.runtime, environment: item.environment, session: item.session.id },
        });
      }
    }
  }
  return entries;
}

function tabIcon(node: TerminalNode): string {
  if (node.file) return "file-01";
  if (node.kind === "Chat") return "bubble-chat";
  if (node.extension) return "plug-socket";
  return "computer-terminal-01";
}

function tabSubtitle(node: TerminalNode): string {
  if (node.file) return node.file.path;
  if (node.extension) return node.extension.extension;
  if (node.harness) return node.harness;
  return node.kind ?? "Terminal";
}

export function tabEntries(state: AppState, selected: SessionPlace | undefined): PaletteEntry[] {
  const found = placedSession(state, selected);
  if (!found || !selected) return [];
  return sessionNodes(found.environment, found.session).map((node) => ({
    id: `tab/${selected.runtime}/${selected.environment}/${selected.session}/${node.id}`,
    section: "tabs",
    title: node.title.trim() || `Tab ${node.id}`,
    subtitle: tabSubtitle(node),
    icon: tabIcon(node),
    keywords: [selected.environment, node.harness ?? "", node.kind ?? ""],
    action: {
      kind: "tab",
      runtime: selected.runtime,
      environment: selected.environment,
      session: selected.session,
      terminal: node.id,
    },
  }));
}

export function paletteEntries(
  state: AppState,
  selected: SessionPlace | undefined,
  hints: Partial<Record<PaletteCommand, string>> = {},
): PaletteEntry[] {
  return [...commandEntries(hints), ...sessionEntries(state), ...tabEntries(state, selected)];
}
