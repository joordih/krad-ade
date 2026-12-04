import { useEffect, useState, type RefObject } from "react";
import type { AgentRef } from "../../../protocol/AgentRef";
import type { ChatMessage } from "../../../protocol/ChatMessage";
import type { Session } from "../../../protocol/Session";
import { historyCommand } from "../../../state/commands/chat";
import type { EnvironmentData } from "../../../protocol/EnvironmentData";
import { sessionNodes } from "../../../state/sessions";
import type { AppStore, RuntimeKey } from "../../../state/store";
import { historyCandidates, historyHits, type HistoryHit, type HistorySource } from "./historySearch";
import { activeHit, searchTranscript, stepHit, type SearchHit } from "./search";

export type TranscriptSearch = {
  searching: boolean;
  setSearching: (searching: boolean) => void;
  query: string;
  changeQuery: (query: string) => void;
  hits: SearchHit[];
  hit: SearchHit | undefined;
  active: number;
  total: number;
  step: (forward: boolean) => void;
  busy: boolean;
  searched: boolean;
  history: HistoryHit[];
  searchHistory: () => Promise<void>;
  jump: (index: number) => void;
};

export function useTranscriptSearch({
  store,
  runtime,
  environment,
  session,
  chat,
  messages,
  scroller,
  onJump,
}: {
  store: AppStore;
  runtime: RuntimeKey;
  environment: EnvironmentData | undefined;
  session: Session | undefined;
  chat: AgentRef;
  messages: readonly ChatMessage[];
  scroller: RefObject<HTMLDivElement | null>;
  onJump?: () => void;
}): TranscriptSearch {
  const [searching, setSearching] = useState(false);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [busy, setBusy] = useState(false);
  const [searched, setSearched] = useState(false);
  const [history, setHistory] = useState<HistoryHit[]>([]);
  const hits = searchTranscript(messages, query);
  const position = hits.length > 0 ? Math.min(Math.max(active, 0), hits.length - 1) : 0;
  const hit = activeHit(hits, position);

  useEffect(() => {
    setActive(0);
    setSearched(false);
    setHistory([]);
  }, [query]);

  useEffect(() => {
    if (!searching || !hit) return;
    jump(hit.index);
  }, [searching, hit?.index, hit?.at, hit?.call, hit?.where]);

  function jump(index: number) {
    const node = scroller.current?.querySelector(`[data-message-index="${index}"]`);
    if (!node) return;
    onJump?.();
    node.scrollIntoView({ block: "center" });
  }

  function changeQuery(value: string) {
    setQuery(value);
    setSearched(false);
    setHistory([]);
  }

  function step(forward: boolean) {
    setActive(stepHit(hits.length, active, forward));
  }

  async function searchHistory() {
    if (!environment || !session) return;
    const candidates = historyCandidates(sessionNodes(environment, session), environment.groups, chat.terminal);
    setSearched(true);
    if (candidates.length === 0) {
      setHistory([]);
      return;
    }
    setBusy(true);
    try {
      const sources = await Promise.all(
        candidates.map(async (candidate): Promise<HistorySource> => {
          try {
            const answer = await store.ask(
              runtime,
              historyCommand(environment.name, {
                chat: candidate.terminal,
                harness: candidate.harness,
                resume: candidate.resume,
                root: candidate.root,
                cursor: { next: 0 },
              }),
            );
            return { candidate, entries: answer.kind === "history" ? answer.entries : [] };
          } catch {
            return { candidate, entries: [] };
          }
        }),
      );
      setHistory(historyHits(sources, query));
    } finally {
      setBusy(false);
    }
  }

  return {
    searching,
    setSearching,
    query,
    changeQuery,
    hits,
    hit,
    active: position,
    total: hits.length,
    step,
    busy,
    searched,
    history,
    searchHistory,
    jump,
  };
}
