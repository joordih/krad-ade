import type { AgentPreset } from "../../../protocol/AgentPreset";
import type { ChatEntry } from "../../../protocol/ChatEntry";
import type { TerminalGroup } from "../../../protocol/TerminalGroup";
import type { TerminalNode } from "../../../protocol/TerminalNode";
import { snippetAround } from "./search";

export type HistoryCandidate = {
  terminal: number;
  title: string;
  harness: AgentPreset;
  resume: string;
  root: string | null;
};

export type HistorySource = { candidate: HistoryCandidate; entries: readonly ChatEntry[] };

export type HistoryHit = { candidate: HistoryCandidate; snippet: string };

const FALLBACK_LIMIT = 8;
const HIT_LIMIT = 12;

export function historyCandidates(
  nodes: readonly TerminalNode[],
  groups: readonly TerminalGroup[],
  current: number,
  limit = FALLBACK_LIMIT,
): HistoryCandidate[] {
  return nodes
    .filter((node) => node.kind === "Chat" && node.id !== current && node.harness != null && node.resume != null)
    .slice(0, limit)
    .map((node) => ({
      terminal: node.id,
      title: node.title,
      harness: node.harness as AgentPreset,
      resume: node.resume as string,
      root: groups.find((group) => group.id === node.group)?.root ?? null,
    }));
}

export function chatEntryText(entry: ChatEntry): string {
  if ("User" in entry) return entry.User.text;
  if (!("Event" in entry)) return "";
  const event = entry.Event;
  if (typeof event === "string") return "";
  if ("Text" in event) return event.Text;
  if ("TextDelta" in event) return event.TextDelta;
  if ("Thinking" in event) return event.Thinking;
  if ("Checklist" in event) return event.Checklist.items.map((item) => item.text).join(" ");
  return "";
}

export function historyHits(sources: readonly HistorySource[], query: string, limit = HIT_LIMIT): HistoryHit[] {
  const wanted = query.trim().toLowerCase();
  if (!wanted) return [];
  const hits: HistoryHit[] = [];
  for (const source of sources) {
    for (const entry of source.entries) {
      const text = chatEntryText(entry);
      const at = text.toLowerCase().indexOf(wanted);
      if (at < 0) continue;
      hits.push({ candidate: source.candidate, snippet: snippetAround(text, at) });
      if (hits.length >= limit) return hits;
    }
  }
  return hits;
}
