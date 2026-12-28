import { describe, expect, it } from "vitest";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { Event } from "../protocol/Event";
import type { Snapshot } from "../protocol/Snapshot";
import { answeredPatch, applyEvent, chatKey, EMPTY_VIEW, fromSnapshot, prependPage, type RuntimeView } from "./runtimeView";
import { indexOfMessage } from "./chats";
import { diagnosticsKey, folderKey } from "./files";
import { acpSeedKey } from "./acp";
import { reviewKey } from "./review";

const chat = { environment: "main", terminal: 4 };

function message(text: string, speaker: ChatMessage["speaker"] = "assistant"): ChatMessage {
  return {
    speaker,
    text,
    parts: text ? [{ text }] : [],
    error: null,
    running: false,
    mentions: [],
    checklist: null,
    rewind: null,
    tool_outputs: {},
  };
}

function event(kind: Event["kind"], seq = 1): Event {
  return { seq, kind };
}

function opened(): RuntimeView {
  return {
    ...EMPTY_VIEW,
    chats: { [chatKey(chat)]: { chat, state: undefined, from: 10, messages: [message("hi", "user")], asks: [], attached: [] } },
  };
}

describe("the message being rewound", () => {
  const target = opened().chats[chatKey(chat)]!.messages[0]!;
  const start = { ...opened(), chats: { [chatKey(chat)]: { ...opened().chats[chatKey(chat)]!, messages: [target] } } };
  const indexIn = (view: RuntimeView) => indexOfMessage(view.chats[chatKey(chat)]!, target);

  it("keeps its index when an earlier page loads", () => {
    expect(indexIn(prependPage(start, chat, 8, [message("a"), message("b")]))).toBe(10);
  });

  it("moves with the messages the runtime puts before it", () => {
    expect(indexIn(applyEvent(start, event({ type: "chat_messages_prepended", chat, count: 3 })))).toBe(13);
  });

  it("is gone once replaced or cut, even by one that reads the same", () => {
    const same = message("hi", "user");
    expect(indexIn(applyEvent(start, event({ type: "chat_message_changed", chat, index: 10, message: same })))).toBeUndefined();
    expect(indexIn(applyEvent(start, event({ type: "chat_messages_cut", chat, len: 10 })))).toBeUndefined();
  });
});

describe("variant runs", () => {
  const runs = {
    runs: [
      {
        id: 1,
        group: 2,
        base_root: "/repo",
        prompt: "Fix refunds",
        test: null,
        created_at: { secs_since_epoch: 1, nanos_since_epoch: 0 },
        variants: [],
        decision: null,
        announced_finished: false,
      },
    ],
    next: 2,
  };

  it("hydrates variant runs from the snapshot", () => {
    const view = fromSnapshot({
      seq: 1,
      environments: [{ name: "main", variant_runs: runs }],
      chats: [],
      bus: { asks: [], statuses: [] },
      attention: { waiting: [], history: [] },
      usage: { shown: [] },
      health: { checks: [] },
    } as never);
    expect(view.environments[0]?.variant_runs).toEqual(runs);
  });

  it("replaces variant runs on an environment change", () => {
    const view = fromSnapshot({
      seq: 1,
      environments: [{ name: "main" }],
      chats: [],
      bus: { asks: [], statuses: [] },
      attention: { waiting: [], history: [] },
      usage: { shown: [] },
      health: { checks: [] },
    } as never);
    const changed = applyEvent(
      view,
      event({ type: "environment_changed", environment: "main", changes: [{ change: "variant_runs", runs }] }),
    );
    expect(changed.environments[0]?.variant_runs).toEqual(runs);
  });
});

describe("chat events", () => {
  it("adds, streams and cuts messages by their absolute index", () => {
    let view = opened();
    view = applyEvent(view, event({ type: "chat_message_added", chat, index: 11, message: message("") }));
    view = applyEvent(view, event({ type: "chat_message_appended", chat, index: 11, text: "Hel" }));
    view = applyEvent(view, event({ type: "chat_message_appended", chat, index: 11, text: "lo" }));
    const shown = view.chats[chatKey(chat)]!;
    expect(shown.messages[1]?.text).toBe("Hello");
    expect(shown.messages[1]?.parts).toEqual([{ text: "Hello" }]);
    view = applyEvent(view, event({ type: "chat_messages_cut", chat, len: 11 }));
    expect(view.chats[chatKey(chat)]!.messages).toHaveLength(1);
  });

  it("forgets the answer a rewind erased and follows the chat from there", () => {
    const key = chatKey(chat);
    const answered = event({ type: "chat_message_added", chat, index: 11, message: message("Old answer") });
    let view = applyEvent(opened(), answered);
    expect(view.turns[key]?.line).toBe("Old answer");
    view = applyEvent(view, event({ type: "chat_messages_cut", chat, len: 3 }));
    expect(view.turns[key]?.line).toBe("");
    expect(view.chats[key]).toMatchObject({ from: 3, messages: [] });
    view = applyEvent(view, event({ type: "chat_message_added", chat, index: 3, message: message("New answer") }));
    expect(view.turns[key]?.line).toBe("New answer");
  });

  it("starts a new text part after a tool and keeps earlier pages in order", () => {
    let view = opened();
    const tool: ChatMessage = { ...message(""), parts: [{ tool: { name: "Bash", kind: "Shell", summary: "ls" } }] };
    view = applyEvent(view, event({ type: "chat_message_added", chat, index: 11, message: tool }));
    view = applyEvent(view, event({ type: "chat_message_appended", chat, index: 11, text: "done" }));
    expect(view.chats[chatKey(chat)]!.messages[1]?.parts.at(-1)).toEqual({ text: "done" });
    view = prependPage(view, chat, 8, [message("a", "user"), message("b")]);
    const shown = view.chats[chatKey(chat)]!;
    expect(shown.from).toBe(8);
    expect(shown.messages.map((known) => known.text)).toEqual(["a", "b", "hi", "done"]);
  });

  it("holds an ask until it is settled", () => {
    let view = opened();
    const ask = { chat, ask: 3, kind: { plan: { plan: "1. test" } }, can_allow_always: false };
    view = applyEvent(view, event({ type: "chat_ask", ...ask }));
    expect(view.chats[chatKey(chat)]!.asks).toHaveLength(1);
    view = applyEvent(view, event({ type: "chat_ask_settled", chat, ask: 3 }));
    expect(view.chats[chatKey(chat)]!.asks).toHaveLength(0);
  });

  it("attaches each image an agent uploads once", () => {
    let view = opened();
    const image = { path: "/r/shot.png", format: "png" as const };
    view = applyEvent(view, event({ type: "chat_image_attached", chat, image }));
    view = applyEvent(view, event({ type: "chat_image_attached", chat, image }));
    expect(view.chats[chatKey(chat)]!.attached).toEqual([image]);
  });

  it("keeps how long a chat took after it closes", () => {
    const known = opened();
    const state = known.chats[chatKey(chat)]!.state!;
    const working_since = { secs_since_epoch: 40, nanos_since_epoch: 0 };
    let view = applyEvent(known, event({ type: "chat_state", chat, state: { ...state, working: true, working_since } }));
    expect(view.turns[chatKey(chat)]).toMatchObject({ since: 40_000 });
    expect(view.turns[chatKey(chat)]!.until).toBeUndefined();
    view = applyEvent(view, event({ type: "chat_closed", chat }));
    expect(view.chats[chatKey(chat)]).toBeUndefined();
    expect(view.turns[chatKey(chat)]!.until).toBeGreaterThan(40_000);
  });
});

describe("file events", () => {
  it("keeps watched folder listings and a file's diagnostics", () => {
    let view = applyEvent(
      EMPTY_VIEW,
      event({
        type: "folder_changed",
        environment: "main",
        dir: "/r",
        entries: [{ name: "main.rs", path: "/r/main.rs", kind: "file" }],
      }),
    );
    expect(view.folders[folderKey("main", "/r")]?.map((entry) => entry.name)).toEqual(["main.rs"]);
    view = applyEvent(
      view,
      event(
        {
          type: "diagnostics",
          environment: "main",
          path: "/r/main.rs",
          diagnostics: [
            {
              range: { start: { line: 2, character: 4 }, end: { line: 2, character: 9 } },
              severity: "warning",
              message: "unused",
            },
          ],
        },
        2,
      ),
    );
    expect(view.diagnostics[diagnosticsKey("main", "/r/main.rs")]?.[0]?.message).toBe("unused");
  });
});

describe("acp offers", () => {
  it("seeds a fresh chat with the offers of offered listings and keeps them through other listings", () => {
    const host = { kind: "local" } as const;
    const modes = { current: "plan", available: [{ id: "plan", name: "Plan", description: null }] };
    const options = [{ id: "thought", name: "Thinking", description: null, category: "thought_level" as const, current: "high", choices: [] }];
    let view = applyEvent(
      EMPTY_VIEW,
      event({ type: "acp_offers", host, agent: "antigravity", listing: { listing: "offered", offered: { models: [], modes, options } } }),
    );
    expect(view.acpSeeds[acpSeedKey(host, "antigravity")]).toEqual({ modes, options });
    view = applyEvent(view, event({ type: "acp_offers", host, agent: "antigravity", listing: { listing: "waiting" } }, 2));
    expect(view.acpSeeds[acpSeedKey(host, "antigravity")]?.options).toEqual(options);
  });
});

describe("attention events", () => {
  const target = { environment: "main", terminal: 4 };
  const notice = { target, kind: "permission" as const, title: "agent 4", at: "2026-11-16T10:01:00Z" };

  it("raises, leaves and clears the queue", () => {
    let view = applyEvent(EMPTY_VIEW, event({ type: "attention_raised", ...notice }));
    expect(view.attention.waiting).toHaveLength(1);
    expect(view.attention.history).toHaveLength(1);
    view = applyEvent(view, event({ type: "attention_left", target }, 2));
    expect(view.attention.waiting).toHaveLength(0);
    view = applyEvent(view, event({ type: "attention_history_cleared" }, 3));
    expect(view.attention.history).toHaveLength(0);
  });
});

describe("model and agent events", () => {
  it("folds models_listed, local_agents_found and host_agents_found into the snapshot", () => {
    let view: RuntimeView = {
      ...EMPTY_VIEW,
      snapshot: {
        models: { listed: [] },
        hosts: { hosts: [], prompts: [], local: [], adapters: [] },
      } as never,
    };
    view = applyEvent(
      view,
      event({
        type: "local_agents_found",
        place: { place: "native" },
        agents: ["ClaudeCode", "Acp:antigravity"],
      }),
    );
    view = applyEvent(
      view,
      event(
        {
          type: "models_listed",
          origin: "listing",
          listed: {
            host: { kind: "local" },
            harness: "Acp:antigravity",
            models: [
              {
                value: "gemini-4-neon",
                name: "Gemini 4 Neon",
                description: null,
                efforts: [],
                default_effort: null,
                thinking_off: false,
                source: null,
                context: null,
                recommended: false,
                aliases: [],
              },
            ],
          },
        },
        2,
      ),
    );
    view = applyEvent(
      view,
      event(
        {
          type: "host_agents_found",
          environment: "remote",
          host: { kind: "ssh", destination: "box" } as never,
          agents: ["Codex", "Acp:antigravity"],
        },
        3,
      ),
    );
    expect(view.snapshot?.hosts.local).toEqual([{ place: { place: "native" }, agents: ["ClaudeCode", "Acp:antigravity"] }]);
    expect(view.snapshot?.hosts.hosts.find((host) => host.environment === "remote")?.agents).toEqual([
      "Codex",
      "Acp:antigravity",
    ]);
    expect(view.snapshot?.models.listed.map((group) => `${group.harness}:${group.models[0]?.value}`)).toEqual([
      "Acp:antigravity:gemini-4-neon",
    ]);
  });
});

describe("session changes", () => {
  it("keeps the latest read of each session", () => {
    const first = applyEvent(
      EMPTY_VIEW,
      event({ type: "session_changes_read", request: 4, environment: "main", session: 2, read: { read: "no_repository" } }),
    );
    expect(first.changes["main/2"]).toEqual({ read: "no_repository" });
    const ready = applyEvent(
      first,
      event({
        type: "session_changes_read",
        request: 5,
        environment: "main",
        session: 2,
        read: { read: "ready", repo: "/r", files: [] },
      }),
    );
    expect(ready.changes["main/2"]).toEqual({ read: "ready", repo: "/r", files: [] });
    expect(EMPTY_VIEW.changes).toEqual({});
  });
});

describe("agent bus events", () => {
  const agent = { environment: "main", terminal: 7 };
  const ask = {
    type: "ask_pending" as const,
    ask: 3,
    agent,
    request: { tool: "Bash", input: {}, suggestions: [] },
    kind: { permission: { tool: "Bash", kind: "Shell" as const, summary: "bun test", title: null, edit: null } },
    can_allow_always: true,
  };
  const status = {
    type: "agent_status" as const,
    agent,
    status: {
      model_id: null,
      model_name: null,
      context_used: null,
      effort: null,
      thinking: null,
      five_hour_used: null,
      seven_day_used: null,
    },
  };

  it("holds a pending ask until it settles", () => {
    let view = applyEvent(EMPTY_VIEW, event(ask));
    expect(view.asks.map((known) => known.ask)).toEqual([3]);
    view = applyEvent(view, event(ask));
    expect(view.asks).toHaveLength(1);
    view = applyEvent(view, event({ type: "ask_settled", ask: 3, settlement: "answered" }));
    expect(view.asks).toEqual([]);
  });

  it("keeps the latest status of an agent", () => {
    let view = applyEvent(EMPTY_VIEW, event(status));
    expect(view.statuses).toHaveLength(1);
    const changed = { ...status, status: { ...status.status, model_name: "Sonnet" } };
    view = applyEvent(view, event(changed, 2));
    expect(view.statuses).toHaveLength(1);
    expect(view.statuses[0]?.status.model_name).toBe("Sonnet");
  });
});

describe("review events", () => {
  it("keeps the probed host and connection of each group", () => {
    const key = reviewKey("main", "/repo");
    const probed = applyEvent(
      EMPTY_VIEW,
      event({ type: "review_answered", request: 7, environment: "main", root: "/repo", answer: { answer: "probed", host: "Github" } }),
    );
    expect(probed.reviews[key]?.probed).toBe("Github");
    const connected = applyEvent(
      probed,
      event({
        type: "review_answered",
        request: 8,
        environment: "main",
        root: "/repo",
        answer: {
          answer: "connected",
          connection: { connection: "ready", host: "Github", me: { id: 1, username: "ana", name: "Ana" } },
        },
      }),
    );
    expect(connected.reviews[key]?.connection).toMatchObject({ state: "ready", host: "Github" });
    expect(EMPTY_VIEW.reviews).toEqual({});
  });

  it("keeps the code host login state", () => {
    const view = applyEvent(
      EMPTY_VIEW,
      event({
        type: "code_host_login",
        host: "Gitlab",
        state: { login: "waiting_for_code", user_code: "ABCD", page: "https://gitlab.test", expires_in: { secs: 60, nanos: 0 } },
        news: null,
      }),
    );
    expect(view.logins.Gitlab).toMatchObject({ login: "waiting_for_code", user_code: "ABCD" });
  });
});

describe("usage and health events", () => {
  it("replaces the usage reading of one host and harness", () => {
    const host = { kind: "local" } as const;
    let view = applyEvent(
      EMPTY_VIEW,
      event({ type: "usage_shown", host, harness: "ClaudeCode", reading: null, note: "starting" }),
    );
    expect(view.usage).toHaveLength(1);
    view = applyEvent(
      view,
      event({ type: "usage_shown", host, harness: "ClaudeCode", reading: null, note: "host_not_ready" }, 2),
    );
    expect(view.usage).toHaveLength(1);
    expect(view.usage[0]?.note).toBe("host_not_ready");
  });

  it("keeps harness checks and forgets them when asked", () => {
    const place = { kind: "this_computer" } as const;
    let view = applyEvent(
      EMPTY_VIEW,
      event({ type: "harness_checked", place, harness: "Codex", check: { state: "checking" } }),
    );
    expect(view.health).toHaveLength(1);
    view = applyEvent(
      view,
      event({ type: "harness_checked", place, harness: "Codex", check: { state: "forgotten" } }, 2),
    );
    expect(view.health).toEqual([]);
  });
});

describe("cloud events", () => {
  function withRunners(): RuntimeView {
    const snapshot = {
      seq: 1,
      runners: {
        shown: [{ runner: 3, state: { state: "connecting" } }],
        buses: [],
        logins: [],
      },
      hosted: [],
    } as unknown as Snapshot;
    return { ...EMPTY_VIEW, snapshot, seq: 1 };
  }

  it("keeps runner state, buses and sign-ins on the snapshot", () => {
    let view = withRunners();
    view = applyEvent(view, event({ type: "runner_changed", runner: 3, state: { state: "ready", linger: "enabled" } }, 2));
    expect(view.snapshot?.runners.shown).toEqual([{ runner: 3, state: { state: "ready", linger: "enabled" } }]);
    const logins = { runner: 3, logins: [{ cli: "claude" as const, login: "signed_in" as const }], claude_token: false };
    view = applyEvent(view, event({ type: "runner_logins_changed", ...logins }, 3));
    expect(view.snapshot?.runners.logins).toEqual([logins]);
    view = applyEvent(view, event({ type: "runner_removed", runner: 3, problem: null }, 4));
    expect(view.snapshot?.runners).toEqual({ shown: [], buses: [], logins: [] });
  });

  it("collects offered patch drafts until they are answered", () => {
    const offered = applyEvent(EMPTY_VIEW, event({ type: "cloud_patch_offered", draft: 5 }));
    expect(offered.cloud.drafts).toEqual([5]);
    expect(answeredPatch(offered, 5).cloud.drafts).toEqual([]);
  });

  it("remembers the last cloud session opened", () => {
    const opened = { environment: "main", session: 4, group: 2, starts: [] };
    const view = applyEvent(EMPTY_VIEW, event({ type: "cloud_session_opened", ...opened }));
    expect(view.cloud.opened).toMatchObject({ environment: "main", session: 4 });
  });
});

describe("kraddie events", () => {
  const empty = (): RuntimeView => ({
    ...EMPTY_VIEW,
    snapshot: { kraddies: { kraddies: [], digests: [] } } as never,
  });

  it("adds, replaces and removes Kraddies by their key", () => {
    let view = applyEvent(empty(), event({ type: "kraddie_changed", kraddie: { key: "fable", kraddie: { name: "Fable" } } as never }));
    expect(view.snapshot?.kraddies.kraddies.map((known) => known.key)).toEqual(["fable"]);
    view = applyEvent(
      view,
      event({ type: "kraddie_changed", kraddie: { key: "fable", kraddie: { name: "Fable II" } } as never }, 2),
    );
    expect(view.snapshot?.kraddies.kraddies).toHaveLength(1);
    expect(view.snapshot?.kraddies.kraddies[0]?.kraddie.name).toBe("Fable II");
    view = applyEvent(view, event({ type: "kraddie_removed", kraddie: "fable" }, 3));
    expect(view.snapshot?.kraddies.kraddies).toEqual([]);
  });

  it("keeps each owner's digest book apart", () => {
    const book = [
      {
        id: 1,
        chat: { environment: "main", session: 1, terminal: 2, title: "Refunds" },
        written: { secs_since_epoch: 10, nanos_since_epoch: 0 },
        facts: ["Refunds fail on Safari"],
        covered: 3,
        author: "harness" as const,
      },
    ];
    let view = applyEvent(empty(), event({ type: "digests_changed", owner: { kraddie: "fable" }, book }));
    expect(view.snapshot?.kraddies.digests).toEqual([{ owner: { kraddie: "fable" }, book }]);
    view = applyEvent(view, event({ type: "digests_changed", owner: "ordinary", book: [] }, 2));
    expect(view.snapshot?.kraddies.digests).toHaveLength(2);
    view = applyEvent(view, event({ type: "digests_changed", owner: { kraddie: "fable" }, book: [] }, 3));
    expect(view.snapshot?.kraddies.digests).toHaveLength(2);
    expect(view.snapshot?.kraddies.digests.find((owned) => owned.owner !== "ordinary")?.book).toEqual([]);
  });
});
