import type { AgentState } from "../../protocol/AgentState";
import type { NodeKind } from "../../protocol/NodeKind";
import type { GlyphName } from "../primitives/glyphs";

export type StateDot = "waiting" | "unread";

const KIND_GLYPH: Record<NodeKind, GlyphName> = {
  Chat: "chat",
  Terminal: "shell",
  File: "file",
  Extension: "views",
};

const STATE_DOT: Record<AgentState, StateDot | undefined> = {
  WaitingForInput: "waiting",
  Done: "unread",
  Idle: undefined,
  Working: undefined,
};

export function tabGlyph(kind: NodeKind): GlyphName {
  return KIND_GLYPH[kind];
}

export function stateDot(state: AgentState): StateDot | undefined {
  return STATE_DOT[state];
}
