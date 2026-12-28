import { useEffect, useRef, useState } from "react";
import type { AgentRef } from "../../protocol/AgentRef";
import type { ChatBookmarks } from "../../protocol/ChatBookmarks";
import type { ChatMessage } from "../../protocol/ChatMessage";
import type { Command } from "../../protocol/Command";
import type { Prompt } from "../../protocol/Prompt";
import type { RewindScope } from "../../protocol/RewindScope";
import type { TerminalNode } from "../../protocol/TerminalNode";
import { cancelQuotaWaitCommand, interruptCommand, rewindCommand, sendNowCommand, unqueueCommand } from "../../state/commands/chat";
import { openChatCommand } from "../../state/commands/sessions";
import {
  bookmarkKey,
  bookmarkedIndexes,
  bookmarkStorage,
  bookmarksOf,
  readBookmarks,
  toggleBookmark,
  writeBookmarks,
} from "../../state/chatBookmarks";
import { environmentNamed } from "../../state/environments";
import { newResumeId } from "../../state/ids";
import { harnessSwitchable, indexOfMessage } from "../../state/chats";
import { chatKey } from "../../state/runtimeView";
import { sessionOfTerminal } from "../../state/sessions";
import type { AppState, AppStore, RuntimeKey } from "../../state/store";
import { sessionLedBy, workerItems } from "../../state/workers";
import { spawnSource } from "../../state/workerSpawns";
import { removableWorktree } from "../../state/workerWorktrees";
import { baseName } from "../../state/paths";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { AskCard } from "./ask/AskCard";
import { ChatStart } from "./ChatStart";
import { QueuedPrompts } from "./composer/QueuedPrompts";
import { Composer } from "./composer/Composer";
import { landingQuestion } from "./landing";
import { Mark } from "./marks";
import { QuotaWait } from "./QuotaWait";
import { Message, type WorkerView } from "./transcript/Message";
import { BookmarksMenu, type BookmarkRow } from "./transcript/BookmarksMenu";
import { RewindDialog } from "./transcript/RewindDialog";
import { SearchBar } from "./transcript/SearchBar";
import { activityLabel } from "./transcript/tools";
import { useTranscriptSearch } from "./transcript/useTranscriptSearch";
import { isActive, subagentsOf } from "../workers/subagents";
import type { SubagentsControl } from "../workers/SubagentsToggle";
import { workerActions } from "../workers/workerActions";
import { WorkersStrip } from "./WorkersStrip";

const FOLLOW_SLACK_PX = 80;
const EARLIER_LABEL = "Show earlier messages";
const SEARCH_LABEL = "Search this chat";
const EMPTY_MESSAGES: ChatMessage[] = [];
const LABEL_LENGTH = 80;
const NO_TEXT = "Message";

function bookmarkLabel(message: ChatMessage | undefined): string {
  const text = message?.text.trim().replace(/\s+/g, " ") ?? "";
  return text ? text.slice(0, LABEL_LENGTH) : NO_TEXT;
}

export function ChatView({
  store,
  state,
  runtime,
  chat,
  node,
  root,
  wide,
  onPick,
  subagents,
}: {
  store: AppStore;
  state: AppState;
  runtime: RuntimeKey;
  chat: AgentRef;
  node: TerminalNode | undefined;
  root: string | null;
  wide: boolean;
  onPick?: (terminal: number) => void;
  subagents?: Omit<SubagentsControl, "active">;
}) {
  const view = state.views[runtime];
  const shown = view?.chats[chatKey(chat)];
  const messages = shown?.messages ?? EMPTY_MESSAGES;
  const scroller = useRef<HTMLDivElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const count = shown?.messages.length ?? 0;
  const lastText = shown?.messages.at(-1)?.text.length ?? 0;
  const working = shown?.state?.working ?? false;
  const activity = working ? activityLabel(messages) : "";
  const storageKey = bookmarkKey(runtime, chat.environment, chat.terminal);
  const [bookmarks, setBookmarks] = useState<ChatBookmarks>([]);
  const [rewinding, setRewinding] = useState<ChatMessage | null>(null);
  const environment = environmentNamed(view?.environments, chat.environment);
  const session = environment ? sessionOfTerminal(environment, chat.terminal) : undefined;
  const search = useTranscriptSearch({
    store,
    runtime,
    environment,
    session,
    chat,
    messages,
    scroller,
    onJump: () => {
      following.current = false;
    },
  });

  const marks = bookmarksOf(messages);
  const marked = bookmarkedIndexes(messages, bookmarks);
  const rows: BookmarkRow[] = marked.map((index) => ({ index, label: bookmarkLabel(messages[index]) }));

  useEffect(() => {
    setBookmarks(readBookmarks(bookmarkStorage(), storageKey));
  }, [storageKey]);

  useEffect(() => {
    const element = scroller.current;
    if (element && following.current) element.scrollTop = element.scrollHeight;
  }, [count, lastText, activity]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "f" && event.key !== "F") return;
      if (!(event.metaKey || event.ctrlKey) || event.altKey) return;
      const focused = document.activeElement;
      const chats = document.querySelectorAll(".chat").length;
      if (!host.current?.contains(focused) && !(focused === document.body && chats === 1)) return;
      event.preventDefault();
      search.setSearching(true);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const send = (command: Command) => sendCommand(store, runtime, command);

  if (!shown) return <ChatStart resume={Boolean(node?.resume)} onOpen={() => send(openChatCommand(chat, node, newResumeId))} />;

  const permissions = store.client(runtime)?.permissions ?? [];
  const landing = shown.messages.length === 0 && shown.from === 0;
  const leadSession = environment ? sessionLedBy(environment, chat.terminal) : undefined;
  const workers = environment ? workerItems(environment, leadSession, view.asks, view.chats, chat.terminal) : [];
  const actions =
    environment && leadSession
      ? workerActions({ store, runtime, environment, lead: leadSession, settings: view.snapshot?.settings, onPick })
      : undefined;
  const canDrive = permissions.includes("drive");
  const canAnswer = permissions.includes("answer");
  const ask = canAnswer ? shown.asks[0] : undefined;
  const rewindIndex = rewinding ? indexOfMessage(shown, rewinding) : undefined;

  function toggleMark(index: number) {
    const bookmark = marks[index];
    if (!bookmark) return;
    const next = toggleBookmark(bookmarks, bookmark);
    setBookmarks(next);
    writeBookmarks(bookmarkStorage(), storageKey, next);
  }

  function submitRewind(scope: RewindScope, prompt: Prompt) {
    if (rewindIndex === undefined) return;
    send(rewindCommand(chat, rewindIndex, prompt, scope));
    setRewinding(null);
  }

  const workerView: WorkerView | undefined =
    workers.length > 0 && leadSession && actions
      ? {
          spawns: spawnSource(shown, leadSession, workers),
          canDrive,
          canAnswer,
          moreOf: (item) =>
            Math.max(
              0,
              view.asks.filter((ask) => ask.agent.environment === chat.environment && ask.agent.terminal === item.terminal).length - 1,
            ),
          hasWorktree: (item) => removableWorktree(environment, leadSession.id, item.terminal) !== undefined,
          onOpen: actions.open,
          onReopen: actions.reopen,
          onStop: (item) => void actions.stop(item),
          onRemoveWorktree: (item) => void actions.removeWorktree(item),
          onAnswer: actions.answer,
        }
      : undefined;
  return (
    <div className={landing ? "chat landing" : "chat"} ref={host}>
      {!landing && (
        <div className="chat-toolbar">
          <button
            className={search.searching ? "chat-tool on" : "chat-tool"}
            title={SEARCH_LABEL}
            aria-label={SEARCH_LABEL}
            aria-pressed={search.searching}
            onClick={() => search.setSearching(!search.searching)}
          >
            <Icon name="search-01" size="sm" />
          </button>
          <BookmarksMenu rows={rows} wide={wide} onJump={search.jump} />
        </div>
      )}
      {search.searching && (
        <SearchBar
          query={search.query}
          total={search.total}
          active={search.active}
          busy={search.busy}
          history={search.history}
          searched={search.searched}
          onQuery={search.changeQuery}
          onStep={search.step}
          onHistory={() => void search.searchHistory()}
          onJump={(terminal) => {
            search.setSearching(false);
            onPick?.(terminal);
          }}
          onClose={() => search.setSearching(false)}
        />
      )}
      <div
        className="transcript"
        ref={scroller}
        onScroll={(event) => {
          const element = event.currentTarget;
          following.current = element.scrollHeight - element.scrollTop - element.clientHeight < FOLLOW_SLACK_PX;
        }}
      >
        <div className="transcript-inner">
          {shown.from > 0 && (
            <button className="earlier" onClick={() => void store.loadEarlier(runtime, chat, shown.from)}>
              {EARLIER_LABEL}
            </button>
          )}
          {shown.messages.map((message, index) => (
            <Message
              key={shown.from + index}
              message={message}
              store={store}
              runtime={runtime}
              worker={workerView}
              index={index}
              active={search.searching && search.hit?.index === index}
              focusCall={search.searching && search.hit?.index === index ? search.hit.call : undefined}
              bookmarked={marked.includes(index)}
              canRewind={canDrive && !working}
              onBookmark={() => toggleMark(index)}
              onRewind={() => setRewinding(message)}
            />
          ))}
          {activity && (
            <div className="working-row" role="status">
              <span className="working-ring" aria-hidden="true" />
              <span className="working-label">{activity}</span>
            </div>
          )}
        </div>
      </div>
      <div className="chat-foot">
        {landing && <div className="chat-question">{landingQuestion(root)}</div>}
        {shown.state?.resume_at && (
          <QuotaWait resumeAt={shown.state.resume_at} onCancel={() => send(cancelQuotaWaitCommand(chat))} />
        )}
        {shown.state?.problem && <div className="chat-problem">{shown.state.problem}</div>}
        <div className="dock">
          {actions && <WorkersStrip items={workers} onOpen={actions.open} />}
          <QueuedPrompts
            queued={shown.state?.queued ?? []}
            onSendNow={!ask && shown.state?.queue_delivery === "anytime" ? (index) => send(sendNowCommand(chat, index)) : undefined}
            onCancel={(index) => send(unqueueCommand(chat, index))}
          />
          {ask && (
            <AskCard
              key={ask.ask}
              ask={ask}
              pending={shown.asks.length}
              send={send}
              wide={wide}
              onStop={canDrive && working ? () => send(interruptCommand(chat)) : undefined}
            />
          )}
          <div className="composer-slot" hidden={ask !== undefined}>
            <Composer
              store={store}
              runtime={runtime}
              chat={chat}
              state={shown.state}
              attached={shown.attached}
              wide={wide}
              send={send}
              subagents={subagents && { ...subagents, active: subagentsOf(view, chat).filter(isActive).length }}
              place={{
                view,
                host: environment?.host,
                root,
                session,
                fresh: landing,
                switchable: harnessSwitchable(runtime, shown),
                inCloud: node?.cloud != null,
                canDrive,
                canAdmin: permissions.includes("admin"),
              }}
            />
          </div>
        </div>
        {landing && root && (
          <div className="landing-place" title={root}>
            <Mark name="folder" />
            <span>{baseName(root)}</span>
          </div>
        )}
      </div>
      {landing && <div className="chat-landing-rest" />}
      {rewinding && rewindIndex !== undefined && (
        <RewindDialog message={rewinding} onCancel={() => setRewinding(null)} onRewind={submitRewind} />
      )}
    </div>
  );
}
