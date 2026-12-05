import type { AgentPreset } from "../../../protocol/AgentPreset";
import type { CommandOffer } from "../../../protocol/CommandOffer";
import type { Skill } from "../../../protocol/Skill";
import type { SkillSettings } from "../../../protocol/SkillSettings";
import { readsSharedSkills } from "../../../state/harnesses";

export type SuggestKind = "mention" | "skill";

export type SuggestTrigger = { kind: SuggestKind; start: number; end: number; query: string };

const MENTION_KEY = "@";
const SKILL_KEY = "/";
const WORD_GAP = " ";
const FOLDER_SUFFIX = "/";
const WHITESPACE = /\s/;
const SHARED_SKILL_INTRO = "Use the skill defined in";
const SHARED_SKILL_STEPS = "read that file first and follow its instructions.";
const SHARED_SKILL_ARGUMENTS = "Arguments:";

export function suggestTrigger(text: string, cursor: number): SuggestTrigger | undefined {
  const before = text.slice(0, cursor);
  let start = before.length;
  while (start > 0 && !WHITESPACE.test(before.charAt(start - 1))) start -= 1;
  const word = before.slice(start);
  const kind: SuggestKind | undefined = word.startsWith(MENTION_KEY) ? "mention" : word.startsWith(SKILL_KEY) ? "skill" : undefined;
  return kind ? { kind, start, end: cursor, query: word.slice(1) } : undefined;
}

export function mentionText(path: string, folder: boolean): string {
  return folder ? `${path}${FOLDER_SUFFIX}` : path;
}

export function accepted(text: string, trigger: SuggestTrigger, value: string): { text: string; cursor: number } {
  const key = trigger.kind === "mention" ? MENTION_KEY : SKILL_KEY;
  const inserted = `${key}${value}${WORD_GAP}`;
  return { text: text.slice(0, trigger.start) + inserted + text.slice(trigger.end), cursor: trigger.start + inserted.length };
}

export function typedKey(text: string, cursor: number, key: SuggestKind): { text: string; cursor: number } {
  const typed = key === "mention" ? MENTION_KEY : SKILL_KEY;
  const gap = cursor > 0 && !WHITESPACE.test(text.charAt(cursor - 1)) ? WORD_GAP : "";
  const inserted = `${gap}${typed}`;
  return { text: text.slice(0, cursor) + inserted + text.slice(cursor), cursor: cursor + inserted.length };
}

export function entryLabels(path: string): { name: string; folder: string } {
  const at = path.lastIndexOf(FOLDER_SUFFIX);
  return at < 0 ? { name: path, folder: "" } : { name: path.slice(at + 1), folder: path.slice(0, at) };
}

export function allowsSkillCall(settings: SkillSettings | undefined, name: string): boolean {
  const disabled = settings?.disabled;
  if (!disabled || disabled.length === 0) return true;
  return !disabled.some((entry) => entry.name === name && (entry.kind === "skill" || entry.kind === "command"));
}

export function needsChatSkills(harness: AgentPreset | undefined, commands: readonly CommandOffer[]): boolean {
  return readsSharedSkills(harness) || commands.length === 0;
}

export function resolveSkills(
  harness: AgentPreset | undefined,
  commands: readonly CommandOffer[],
  chatSkills: readonly Skill[] | undefined,
): readonly Skill[] | undefined {
  if (!needsChatSkills(harness, commands)) {
    return commands.map((command) => ({ name: command.name, description: command.description, source: { from: "claude" } }));
  }
  return chatSkills;
}

function matchRank(name: string, description: string, wanted: string): number {
  const lower = name.toLowerCase();
  if (lower.startsWith(wanted)) return 0;
  if (lower.includes(wanted)) return 1;
  if (description.toLowerCase().includes(wanted)) return 2;
  return -1;
}

export function matchingSkills<T extends { name: string; description: string }>(
  skills: readonly T[],
  query: string,
  settings?: SkillSettings,
): T[] {
  const wanted = query.toLowerCase();
  const ranked: Array<{ rank: number; skill: T }> = [];
  for (const skill of skills) {
    if (!allowsSkillCall(settings, skill.name)) continue;
    const rank = matchRank(skill.name, skill.description, wanted);
    if (rank >= 0) ranked.push({ rank, skill });
  }
  ranked.sort((left, right) => left.rank - right.rank);
  return ranked.map((entry) => entry.skill);
}

export function sharedSkillMessage(message: string, skillFile: string): string {
  const trimmed = message.trim();
  const gap = trimmed.search(WHITESPACE);
  const args = gap < 0 ? "" : trimmed.slice(gap).trim();
  const order = `${SHARED_SKILL_INTRO} ${skillFile}: ${SHARED_SKILL_STEPS}`;
  return args ? `${order}\n${SHARED_SKILL_ARGUMENTS} ${args}` : order;
}

export function skillMessage(
  harness: AgentPreset | undefined,
  message: string,
  chatSkills: readonly Skill[] | undefined,
  settings?: SkillSettings,
): string {
  if (!readsSharedSkills(harness) || !chatSkills) return message;
  const trimmed = message.trimStart();
  if (!trimmed.startsWith(SKILL_KEY)) return message;
  const rest = trimmed.slice(SKILL_KEY.length);
  const gap = rest.search(WHITESPACE);
  const name = gap < 0 ? rest : rest.slice(0, gap);
  if (!name || !allowsSkillCall(settings, name)) return message;
  const skill = chatSkills.find((item) => item.name === name);
  if (!skill || skill.source.from !== "shared") return message;
  return sharedSkillMessage(message, skill.source.file);
}
