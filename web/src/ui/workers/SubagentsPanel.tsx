import { useEffect, useState } from "react";
import type { AgentRef } from "../../protocol/AgentRef";
import { chatKey } from "../../state/chats";
import { environmentNamed } from "../../state/environments";
import { sessionOfTerminal } from "../../state/sessions";
import type { AppState, AppStore, RuntimeKey } from "../../state/store";
import { sessionLedBy } from "../../state/workers";
import { removableWorktree } from "../../state/workerWorktrees";
import { ChatView } from "../chat/ChatView";
import { Icon } from "../primitives/Icon";
import { SubagentLogo, SubagentsList } from "./SubagentsList";
import { isActive, subagentsOf, subagentsSummary, subagentTook, type Subagent } from "./subagents";
import { openSessionOf, workerActions } from "./workerActions";

const TITLE = "Subagents";
const CLOSE = "Close the subagents panel";
const BACK = "Back to subagents";
const FULL = "Open in its own session";
const STOP = "Stop subagent";
const REOPEN = "Reopen";
const REMOVE_WORKTREE = "Remove worktree";
const CLOSED_NOTE = "This subagent is closed. Reopen it to read its conversation and go on.";
const STARTING_NOTE = "This subagent is starting…";
const SEPARATOR = " · ";
const TICK_MS = 1000;

function useNow(ticking: boolean): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    setNow(Date.now());
    if (!ticking) return;
    const timer = setInterval(() => setNow(Date.now()), TICK_MS);
    return () => clearInterval(timer);
  }, [ticking]);
  return now;
}

export function SubagentsPanel({
  store,
  state,
  runtime,
  lead,
  wide,
  onPick,
  onClose,
}: {
  store: AppStore;
  state: AppState;
  runtime: RuntimeKey;
  lead: AgentRef;
  wide: boolean;
  onPick: (terminal: number) => void;
  onClose: () => void;
}) {
  const [opened, setOpened] = useState<string>();
  const view = state.views[runtime];
  const agents = view ? subagentsOf(view, lead) : [];
  const now = useNow(agents.some(isActive));
  const agent = agents.find((known) => chatKey(known.chat) === opened);
  const canDrive = store.client(runtime)?.permissions?.includes("drive") ?? false;
  const environment = environmentNamed(view?.environments, lead.environment);
  const session = sessionLedBy(environment, lead.terminal);
  const actions =
    environment && session
      ? workerActions({ store, runtime, environment, lead: session, settings: view?.snapshot?.settings, onPick })
      : undefined;

  function goTo({ chat, item, place }: Subagent) {
    if (!wide) onClose();
    if (place === undefined) actions?.show(item);
    else if (item.session) openSessionOf(store, runtime, chat.environment, item.session.id);
  }

  function closedBody({ item, place }: Subagent) {
    if (item.worker.session != null) return <div className="subagents-empty">{STARTING_NOTE}</div>;
    const worktree =
      place === undefined && session !== undefined && removableWorktree(environment, session.id, item.terminal) !== undefined;
    return (
      <div className="subagents-empty">
        <span>{CLOSED_NOTE}</span>
        <div className="worker-actions">
          {item.reopenable && (
            <button type="button" className="button primary" disabled={!canDrive} onClick={() => actions?.revive(item)}>
              {REOPEN}
            </button>
          )}
          {worktree && canDrive && (
            <button type="button" className="button" onClick={() => void actions?.removeWorktree(item)}>
              {REMOVE_WORKTREE}
            </button>
          )}
        </div>
      </div>
    );
  }

  function conversation({ chat, item }: Subagent) {
    const home = environmentNamed(view?.environments, chat.environment);
    const place = home && sessionOfTerminal(home, chat.terminal);
    return (
      <ChatView
        key={chatKey(chat)}
        store={store}
        state={state}
        runtime={runtime}
        chat={chat}
        node={item.node}
        root={home?.groups.find((group) => group.id === place?.group)?.root ?? null}
        wide={wide}
      />
    );
  }

  function detail(shown: Subagent) {
    const status = [shown.status, subagentTook(shown, now)].filter(Boolean).join(SEPARATOR);
    return (
      <>
        <header className="subagents-head">
          <button type="button" className="round" title={BACK} aria-label={BACK} onClick={() => setOpened(undefined)}>
            <Icon name="arrow-left-01" size="sm" />
          </button>
          <SubagentLogo agent={shown} />
          <div className="subagent-text">
            <span className="subagent-title" title={shown.title}>{shown.title}</span>
            <span className="subagent-detail" title={status}>{status}</span>
          </div>
          {shown.item.open && shown.place === undefined && canDrive && (
            <button type="button" className="round" title={STOP} aria-label={STOP} onClick={() => void actions?.stop(shown.item)}>
              <Icon name="stop-circle" size="sm" tone="error" />
            </button>
          )}
          {shown.item.open && (
            <button type="button" className="round" title={FULL} aria-label={FULL} onClick={() => goTo(shown)}>
              <Icon name="square-arrow-up-right" size="sm" />
            </button>
          )}
          {closeButton}
        </header>
        <div className="subagents-body">{shown.item.open ? conversation(shown) : closedBody(shown)}</div>
      </>
    );
  }

  const closeButton = (
    <button type="button" className="round" title={CLOSE} aria-label={CLOSE} onClick={onClose}>
      <Icon name="cancel-01" size="sm" />
    </button>
  );

  const panel = (
    <aside className={wide ? "subagents-panel" : "subagents-panel sheet"} aria-label={TITLE}>
      {agent ? (
        detail(agent)
      ) : (
        <>
          <header className="subagents-head">
            <h2 className="subagents-title">{TITLE}</h2>
            {closeButton}
          </header>
          <SubagentsList agents={agents} now={now} onOpen={(known) => setOpened(chatKey(known.chat))} />
          {agents.length > 0 && <footer className="subagents-foot">{subagentsSummary(agents)}</footer>}
        </>
      )}
    </aside>
  );
  if (wide) return panel;
  return (
    <>
      <button type="button" className="menu-scrim" aria-label={CLOSE} onClick={onClose} />
      {panel}
    </>
  );
}
