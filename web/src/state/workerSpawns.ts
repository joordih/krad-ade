import type { ChatMessage } from "../protocol/ChatMessage";
import type { Session } from "../protocol/Session";
import type { ShownOutput } from "../protocol/ShownOutput";
import type { ToolCall } from "../protocol/ToolCall";
import type { ChatView } from "./chats";
import { leadOf, workerTitle, type WorkerItem } from "./workers";

const SPAWN_TOOL = "mcp__krad_code__agent_spawn";
const SPAWNED = /\bStarted worker (\d+) in (?:a session of its own|the (.+?) environment; add --environment)/g;
const WORKER_NAME_CHARS = 40;
const ELLIPSIS = "…";
const SPAWN_COMMAND = /^\s*(?:"(?:[^"]*[\\/])?krad-ade-agents(?:\.exe)?"|'(?:[^']*[\\/])?krad-ade-agents(?:\.exe)?'|(?:[^\s'"]*[\\/])?krad-ade-agents(?:\.exe)?)\s+spawn\s/;

export type WorkerSpot = { at: number; call: ToolCall; item: WorkerItem };

export type SpawnSource = {
  environment: string;
  workers: readonly WorkerItem[];
  unambiguous: ReadonlyMap<string, WorkerItem>;
};

export function workerName(task: string): string {
  const title = Array.from(workerTitle(task));
  if (title.length <= WORKER_NAME_CHARS) return title.join("");
  return `${title.slice(0, WORKER_NAME_CHARS - 1).join("").trimEnd()}${ELLIPSIS}`;
}

function isSpawn(call: ToolCall): boolean {
  return call.name === SPAWN_TOOL;
}

function counted(names: readonly string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const name of names) counts.set(name, (counts.get(name) ?? 0) + 1);
  return counts;
}

export function spawnSource(
  chat: Pick<ChatView, "chat" | "from" | "messages">,
  lead: Session | undefined,
  workers: readonly WorkerItem[],
): SpawnSource {
  const calls = counted(
    chat.messages
      .flatMap((message) => message.parts)
      .flatMap((part) => ("tool" in part && isSpawn(part.tool) ? [part.tool.summary] : [])),
  );
  const names = counted([
    ...workers.map((item) => workerName(item.worker.task)),
    ...(leadOf(lead)?.away ?? []).map((away) => workerName(away.task)),
  ]);
  const isWhole = chat.from === 0;
  const single = workers
    .map((item) => [workerName(item.worker.task), item] as const)
    .filter(([name]) => isWhole && calls.get(name) === 1 && names.get(name) === 1);
  return { environment: chat.chat.environment, workers, unambiguous: new Map(single) };
}

function reportedWorker(text: string, { environment, workers }: SpawnSource): WorkerItem | undefined {
  const [spawned, ...others] = [...text.matchAll(SPAWNED)];
  if (!spawned || others.length > 0) return undefined;
  const [, terminal, place] = spawned;
  if (place !== undefined && place.trim() !== environment) return undefined;
  return workers.find((worker) => worker.terminal === Number(terminal));
}

function startedWorker(call: ToolCall, output: ShownOutput | undefined, source: SpawnSource): WorkerItem | undefined {
  if (output?.failure != null) return undefined;
  if (isSpawn(call)) return output ? reportedWorker(output.text, source) : source.unambiguous.get(call.summary);
  if (call.kind !== "Shell" || !output || !SPAWN_COMMAND.test(call.summary)) return undefined;
  return reportedWorker(output.text, source);
}

export function workerCardSpots(message: ChatMessage, source: SpawnSource): WorkerSpot[] {
  if (message.speaker === "user") return [];
  const spots = new Map<number, WorkerSpot>();
  message.parts.forEach((part, at) => {
    if (!("tool" in part)) return;
    const call = part.tool;
    const item = startedWorker(call, call.id ? message.tool_outputs[call.id] : undefined, source);
    if (item) spots.set(item.terminal, { at, call, item });
  });
  return [...spots.values()].sort((left, right) => left.at - right.at);
}
