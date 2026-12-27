import { useEffect, useRef, useState } from "react";
import type { AgentRef } from "../../protocol/AgentRef";
import { chatKey, type ChatKey } from "../../state/chats";
import { TOGGLE_PANEL_EVENT } from "../../state/keymap";
import type { RuntimeView } from "../../state/runtimeView";
import { SIDE_PANEL_EVENT } from "../../state/sidePanel";
import type { RuntimeKey } from "../../state/store";
import { NO_WATCH, watched } from "./subagentOffer";
import { subagentsOf } from "./subagents";

export type SubagentsLead = { runtime: RuntimeKey; chat: AgentRef };

export type SubagentsPanelState = {
  lead: SubagentsLead | undefined;
  shows: (runtime: RuntimeKey, chat: AgentRef) => boolean;
  toggle: (runtime: RuntimeKey, chat: AgentRef) => void;
  close: () => void;
};

const REPLACED_BY = [TOGGLE_PANEL_EVENT, SIDE_PANEL_EVENT] as const;

function leadKey({ runtime, chat }: SubagentsLead): ChatKey {
  return `${runtime}/${chatKey(chat)}`;
}

export function useSubagentsPanel({
  view,
  runtime,
  chat,
  offers,
}: {
  view: RuntimeView | undefined;
  runtime: RuntimeKey | undefined;
  chat: AgentRef | undefined;
  offers: boolean;
}): SubagentsPanelState {
  const [lead, setLead] = useState<SubagentsLead>();
  const watch = useRef(NO_WATCH);
  const declined = useRef(new Set<ChatKey>());

  function close() {
    if (lead) declined.current.add(leadKey(lead));
    setLead(undefined);
  }

  useEffect(() => {
    for (const event of REPLACED_BY) addEventListener(event, close);
    return () => {
      for (const event of REPLACED_BY) removeEventListener(event, close);
    };
  });

  useEffect(() => {
    if (!view || !runtime || !chat) return;
    const here = { runtime, chat };
    const agents = subagentsOf(view, chat).map((agent) => chatKey(agent.chat));
    const next = watched(watch.current, leadKey(here), agents);
    watch.current = next.watch;
    if (next.started && offers && !declined.current.has(leadKey(here))) setLead(here);
  });

  const shows = (at: RuntimeKey, known: AgentRef) => lead !== undefined && leadKey(lead) === leadKey({ runtime: at, chat: known });

  return {
    lead,
    shows,
    toggle: (at, known) => (shows(at, known) ? close() : setLead({ runtime: at, chat: known })),
    close,
  };
}
