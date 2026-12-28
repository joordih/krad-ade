import type { ChatKey } from "../../state/chats";

export type SubagentWatch = { lead: ChatKey | undefined; seen: ReadonlySet<ChatKey> };

export const NO_WATCH: SubagentWatch = { lead: undefined, seen: new Set() };

export function watched(watch: SubagentWatch, lead: ChatKey, agents: readonly ChatKey[]): { watch: SubagentWatch; started: boolean } {
  const known = watch.lead === lead;
  const seen = known ? watch.seen : new Set<ChatKey>();
  const started = known && agents.some((agent) => !seen.has(agent));
  if (known && !started) return { watch, started };
  return { watch: { lead, seen: new Set([...seen, ...agents]) }, started };
}
