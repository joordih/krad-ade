import { describe, expect, it } from "vitest";
import type { ChatMessage } from "../protocol/ChatMessage";
import type { Event } from "../protocol/Event";
import { applyEvent, chatKey, EMPTY_VIEW, prependPage, type RuntimeView } from "./runtimeView";
import { diagnosticsKey, folderKey } from "./files";
import { acpSeedKey } from "./acp";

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
      event({ type: "acp_offers", host, agent: "gemini-cli", listing: { listing: "offered", offered: { models: [], modes, options } } }),
    );
    expect(view.acpSeeds[acpSeedKey(host, "gemini-cli")]).toEqual({ modes, options });
    view = applyEvent(view, event({ type: "acp_offers", host, agent: "gemini-cli", listing: { listing: "waiting" } }, 2));
    expect(view.acpSeeds[acpSeedKey(host, "gemini-cli")]?.options).toEqual(options);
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
