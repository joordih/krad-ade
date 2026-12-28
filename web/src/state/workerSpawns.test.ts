import { describe, expect, it } from "vitest";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { Session } from "../protocol/Session";
import type { ToolCall } from "../protocol/ToolCall";
import { workerItem } from "./workers";
import { spawnSource, workerCardSpots } from "./workerSpawns";

const TASK = "Fix the refunds";
const LOCAL_ANSWER = "in a session of its own";

function answerFrom(environment: string): string {
  return `in the ${environment} environment; add --environment "${environment}" to read, send, wait and close to follow it`;
}

function spawn(id: string, summary = TASK): ToolCall {
  return { id, name: "mcp__krad_code__agent_spawn", kind: "Subagent", summary };
}

function shell(id: string, summary: string): ToolCall {
  return { id, name: "Bash", kind: "Shell", summary };
}

function message(calls: ToolCall[], outputs: ChatMessage["tool_outputs"] = {}): ChatMessage {
  return {
    speaker: "assistant",
    text: "",
    parts: calls.map((tool) => ({ tool })),
    error: null,
    running: false,
    mentions: [],
    checklist: null,
    rewind: null,
    tool_outputs: outputs,
  };
}

type Setup = { tasks?: [number, string][]; away?: string[]; earlier?: ToolCall[]; from?: number };

function shown(calls: ToolCall[], outputs: ChatMessage["tool_outputs"], setup: Setup = {}) {
  const { tasks = [[7, TASK]], away = [], earlier = [], from = 0 } = setup;
  const workers = tasks.map(([terminal, task]) => workerItem(undefined, { terminal, task }, []));
  const lead = {
    lead: { away: away.map((task) => ({ environment: "mini", terminal: 7, task, owes_report: true })) },
  } as unknown as Session;
  const last = message(calls, outputs);
  const chat = { chat: { environment: "main", terminal: 2 }, from, messages: [message(earlier), last] };
  return workerCardSpots(last, spawnSource(chat, lead, workers)).map(({ call, item }) => [call.id, item.terminal]);
}

function answered(text: string, failure: string | null = null): ChatMessage["tool_outputs"] {
  return { a: { text, failure } };
}

describe("the worker an agent_spawn call started", () => {
  const twins: Setup = { tasks: [[11, TASK], [12, TASK]] };

  it("is the one its answer names", () => {
    expect(shown([spawn("a")], answered(`Started worker 11 ${LOCAL_ANSWER}`), twins)).toEqual([["a", 11]]);
    expect(shown([spawn("a")], answered(`Started worker 99 ${LOCAL_ANSWER}`), twins)).toEqual([]);
  });

  it("is never a local namesake when it runs in another environment", () => {
    expect(shown([spawn("a")], answered(`Started worker 40 ${answerFrom("mini")}`))).toEqual([]);
    expect(shown([spawn("a")], answered(`Started worker 7 ${answerFrom("mini")}`))).toEqual([]);
    expect(shown([spawn("a")], answered(`Started worker 7 ${answerFrom("main")}`))).toEqual([["a", 7]]);
  });

  it("is unknown after a failure or an answer that names none", () => {
    expect(shown([spawn("a")], answered(`Started worker 7 ${LOCAL_ANSWER}`, "Exited with code 1"))).toEqual([]);
    expect(shown([spawn("a")], answered("mini is not an environment of this app"))).toEqual([]);
  });

  it("is found by its name without an answer only when nothing else has it", () => {
    expect(shown([spawn("a")], {})).toEqual([["a", 7]]);
    expect(shown([spawn("a")], {}, twins)).toEqual([]);
    expect(shown([spawn("a")], {}, { away: [TASK] })).toEqual([]);
    expect(shown([spawn("a")], {}, { earlier: [spawn("z")] })).toEqual([]);
    expect(shown([spawn("a")], {}, { from: 20 })).toEqual([]);
  });

  it("is found by the role that names it", () => {
    const role = "Security reviewer of every change in the workspace";
    const summary = "Security reviewer of every change in th…";
    const setup: Setup = { tasks: [[7, TASK], [8, role]] };
    expect(shown([spawn("a", summary)], {}, setup)).toEqual([["a", 8]]);
    expect(shown([spawn("a", summary)], answered(`Started worker 8 ${LOCAL_ANSWER}`), setup)).toEqual([["a", 8]]);
    expect(shown([spawn("a", summary)], answered(`Started worker 8 ${answerFrom("mini")}`), setup)).toEqual([]);
  });
});

describe("the worker a shell command started", () => {
  const command = `krad-ade-agents spawn ${TASK}`;

  it("is the one its answer names, at the latest command that names it", () => {
    const text = `Started worker 7 ${LOCAL_ANSWER}`;
    const outputs = { a: { text, failure: null }, b: { text, failure: null } };
    expect(shown([shell("a", command), shell("b", command)], outputs)).toEqual([["b", 7]]);
    expect(shown([shell("a", command)], answered("no", "failed"))).toEqual([]);
    expect(shown([shell("a", "bun test")], {})).toEqual([]);
  });

  it("is unknown until its answer arrives, whatever known task the command mentions", () => {
    expect(shown([shell("a", command)], {})).toEqual([]);
    expect(shown([shell("a", `krad-ade-agents spawn "${TASK} of the new shop"`)], {})).toEqual([]);
    expect(shown([shell("a", command)], answered(`Started worker 8 ${LOCAL_ANSWER}`), { tasks: [[7, TASK], [8, "Other"]] })).toEqual([["a", 8]]);
  });

  it("comes only from a command that runs the spawn, not one that mentions it", () => {
    const answer = `Started worker 7 ${LOCAL_ANSWER}`;
    const mentions = [`echo '${command} ${answer}'`, `rg "krad-ade-agents spawn " src`, `not-krad-ade-agents spawn ${TASK}`];
    for (const summary of mentions) expect(shown([shell("a", summary)], answered(answer))).toEqual([]);
    const runs = [`/opt/krad/krad-ade-agents spawn ${TASK}`, `"/Applications/Krad ADE/krad-ade-agents" spawn ${TASK}`];
    for (const summary of runs) expect(shown([shell("a", summary)], answered(answer))).toEqual([["a", 7]]);
  });

  it("follows the environment and leaves out what is ambiguous", () => {
    expect(shown([shell("a", command)], answered(`Started worker 7 ${answerFrom("mini")}`))).toEqual([]);
    const both = `Started worker 7 ${LOCAL_ANSWER}\nStarted worker 8 ${LOCAL_ANSWER}`;
    expect(shown([shell("a", command)], answered(both), { tasks: [[7, TASK], [8, "Other"]] })).toEqual([]);
  });
});
