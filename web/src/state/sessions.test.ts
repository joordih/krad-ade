import { describe, expect, it } from "vitest";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import type { Session } from "../protocol/Session";
import type { TerminalNode } from "../protocol/TerminalNode";
import { groupsOf, groupTitle, sessionOfTerminal, shownNode } from "./sessions";
import { EMPTY_VIEW } from "./runtimeView";
import { LOCAL, runnerKey } from "./runtimes";
import type { AppState } from "./store";

function node(id: number, kind: TerminalNode["kind"] = "Terminal"): TerminalNode {
  return { id, title: `tab ${id}`, state: "Idle", text_scale: 1, kind };
}

const chatTabs: Session["tabs"] = {
  tabs: [{ id: 1, name: "Chat", arrangement: "Max", tiles: [{ id: 10, share: 1 }], main_ratio: 1 }],
  active: 1,
  next_tab: 2,
};
const terminalTabs: Session["tabs"] = {
  tabs: [{ id: 1, name: "Shell", arrangement: "Max", tiles: [{ id: 20, share: 1 }], main_ratio: 1 }],
  active: 1,
  next_tab: 2,
};

function session(id: number, tabs: Session["tabs"], lastChat: number | null): Session {
  return { id, group: null, name: `Session ${id}`, tabs, panes: { panes: [], root: { pane: 0 }, next_id: 1 }, last_chat: lastChat };
}

describe("shown tab", () => {
  const sessions = session(1, chatTabs, 10);
  const nodes = [node(20), node(10, "Chat")];

  it("follows the picked tab, then the last chat, then the first chat", () => {
    expect(shownNode(nodes, sessions, 20)?.id).toBe(20);
    expect(shownNode(nodes, sessions)?.id).toBe(10);
    expect(shownNode(nodes, session(1, terminalTabs, null))?.id).toBe(10);
    expect(shownNode([node(20)], session(1, terminalTabs, null))?.id).toBe(20);
    expect(shownNode([], sessions)).toBeUndefined();
  });
});

describe("the session of a terminal", () => {
  it("finds the session whose tabs hold it", () => {
    const environment = { name: "main", nodes: [], meta: {}, next_id: 30, groups: [], sessions: [session(1, chatTabs, null), session(2, terminalTabs, null)] } as unknown as EnvironmentData;
    expect(sessionOfTerminal(environment, 20)?.id).toBe(2);
    expect(sessionOfTerminal(environment, 10)?.id).toBe(1);
    expect(sessionOfTerminal(environment, 99)).toBeUndefined();
  });
});

describe("sessions without a project", () => {
  it("keeps local ones apart from hosted ones and aims each at its own runtime", () => {
    const runner = runnerKey(3);
    const local = { name: "main", nodes: [node(10, "Chat")], groups: [], sessions: [session(1, chatTabs, null)] };
    const remote = { name: "hosted-1", nodes: [node(10, "Chat")], groups: [], sessions: [session(1, chatTabs, null)] };
    const hosted = [{ environment: "hosted-1", session: 1, origin: { environment: "main", group: null } }];
    const state = {
      status: { status: "connecting" },
      views: {
        [LOCAL]: { ...EMPTY_VIEW, environments: [local] },
        [runner]: { ...EMPTY_VIEW, environments: [remote], snapshot: { hosted } },
      },
    } as unknown as AppState;
    const groups = groupsOf(state, "main");
    expect(groups.map(groupTitle)).toEqual(["Ungrouped", "Cloud"]);
    expect(groups.map(({ sessions: [first] }) => [first?.runtime, first?.environment, first?.cloud])).toEqual([
      [LOCAL, "main", false],
      [runner, "hosted-1", true],
    ]);
  });
});
