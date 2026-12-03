import { useEffect, useRef, useState } from "react";
import type { AgentRef } from "../../protocol/AgentRef";
import type { ChatBookmarks } from "../../protocol/ChatBookmarks";
import type { ChatMessage } from "../../protocol/ChatMessage";
import type { Command } from "../../protocol/Command";
import type { Prompt } from "../../protocol/Prompt";
import type { RewindScope } from "../../protocol/RewindScope";
import type { TerminalNode } from "../../protocol/TerminalNode";
import { cancelQuotaWaitCommand, rewindCommand } from "../../state/commands/chat";
import { nextSessionId, openChatCommand } from "../../state/commands/sessions";
import {
  answerWorkerAskCommand,
  closeWorkerCommand,
  removeWorkerWorktreeCommand,
  reopenWorkerCommands,
} from "../../state/commands/workers";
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
import { harnessSwitchable } from "../../state/chats";
import { harnessLabel } from "../../state/harnesses";
import type { AskAnswer } from "../../protocol/AskAnswer";
import type { PendingAsk } from "../../protocol/PendingAsk";
import { chatKey } from "../../state/runtimeView";
import { sessionOfTerminal } from "../../state/sessions";
import type { AppState, AppStore, RuntimeKey } from "../../state/store";
import {
  REMOVE_WORKTREE_CONFIRM,
  REMOVE_WORKTREE_DETAIL,
  REMOVE_WORKTREE_TITLE,
  STOP_WORKER_CONFIRM,
  STOP_WORKER_DETAIL,
  STOP_WORKER_TITLE,
  sessionLedBy,
  workerItems,
  workerWorktree,
  type WorkerItem,
} from "../../state/workers";
import { confirmDialog } from "../../state/dialogs";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { AskCard } from "./ask/AskCard";
import { ChatStart } from "./ChatStart";
import { Composer } from "./composer/Composer";
import { QuotaWait } from "./QuotaWait";
import { Message, type WorkerView } from "./transcript/Message";
import { BookmarksMenu, type BookmarkRow } from "./transcript/BookmarksMenu";
import { RewindDialog } from "./transcript/RewindDialog";
import { SearchBar } from "./transcript/SearchBar";
import { useTranscriptSearch } from "./transcript/useTranscriptSearch";

const FOLLOW_SLACK_PX = 80;
const CHAT_QUESTION = "What should we work on in krad?";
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
}: {
  store: AppStore;
  state: AppState;
  runtime: RuntimeKey;
  chat: AgentRef;
  node: TerminalNode | undefined;
  root: string | null;
  wide: boolean;
  onPick?: (terminal: number) => void;
}) {
  const view = state.views[runtime];
  const shown = view?.chats[chatKey(chat)];
  const messages = shown?.messages ?? EMPTY_MESSAGES;
  const scroller = useRef<HTMLDivElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const count = shown?.messages.length ?? 0;
  const lastText = shown?.messages.at(-1)?.text.length ?? 0;
  const storageKey = bookmarkKey(runtime, chat.environment, chat.terminal);
  const [bookmarks, setBookmarks] = useState<ChatBookmarks>([]);
  const [rewinding, setRewinding] = useState<number | null>(null);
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
  }, [count, lastText]);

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
  const workers = environment ? workerItems(environment, leadSession, view.asks, view.chats) : [];
  const settings = view.snapshot?.settings;
  const canDrive = permissions.includes("drive");
  const canAnswer = permissions.includes("answer");
  const idle = !(shown.state?.working ?? false);
  const rewindMessage = rewinding !== null ? messages[rewinding] : undefined;

  function toggleMark(index: number) {
    const bookmark = marks[index];
    if (!bookmark) return;
    const next = toggleBookmark(bookmarks, bookmark);
    setBookmarks(next);
    writeBookmarks(bookmarkStorage(), storageKey, next);
  }

  function submitRewind(scope: RewindScope, prompt: Prompt) {
    if (!shown || rewinding === null) return;
    send(rewindCommand(chat, shown.from + rewinding, prompt, scope));
    setRewinding(null);
  }

  function focusWorker(item: WorkerItem) {
    onPick?.(item.terminal);
  }

  function reopenWorker(item: WorkerItem) {
    if (!environment || !leadSession) return;
    const reopen = item.worker.reopen;
    if (!reopen) return;
    const label = harnessLabel(settings, reopen.harness);
    const commands = reopenWorkerCommands(
      environment.name,
      leadSession.id,
      nextSessionId(environment.sessions),
      item.worker,
      label,
      newResumeId,
    );
    for (const command of commands) send(command);
    focusWorker(item);
  }

  function openWorker(item: WorkerItem) {
    if (item.open) {
      focusWorker(item);
      return;
    }
    reopenWorker(item);
  }

  async function stopWorker(item: WorkerItem) {
    if (!environment || !leadSession) return;
    const confirmed = await confirmDialog({
      title: STOP_WORKER_TITLE,
      detail: STOP_WORKER_DETAIL,
      confirmLabel: STOP_WORKER_CONFIRM,
      tone: "destructive",
    });
    if (!confirmed) return;
    send(closeWorkerCommand(environment.name, leadSession.id, item.terminal, "cancel_turn", "keep"));
  }

  async function removeWorktree(item: WorkerItem) {
    if (!environment || item.group == null) return;
    const confirmed = await confirmDialog({
      title: REMOVE_WORKTREE_TITLE,
      detail: REMOVE_WORKTREE_DETAIL,
      confirmLabel: REMOVE_WORKTREE_CONFIRM,
      tone: "destructive",
    });
    if (!confirmed) return;
    send(removeWorkerWorktreeCommand(environment.name, item.group));
  }

  function answerWorker(ask: PendingAsk, answer: AskAnswer) {
    send(answerWorkerAskCommand(ask, answer));
  }

  const workerView: WorkerView | undefined =
    workers.length > 0
      ? {
          items: workers,
          canDrive,
          canAnswer,
          moreOf: (item) =>
            Math.max(
              0,
              view.asks.filter((ask) => ask.agent.environment === chat.environment && ask.agent.terminal === item.terminal).length - 1,
            ),
          hasWorktree: (item) => (environment ? workerWorktree(environment, item.worker)?.worktree != null : false),
          onOpen: openWorker,
          onReopen: reopenWorker,
          onStop: (item) => void stopWorker(item),
          onRemoveWorktree: (item) => void removeWorktree(item),
          onAnswer: answerWorker,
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
              canRewind={canDrive && idle}
              onBookmark={() => toggleMark(index)}
              onRewind={() => setRewinding(index)}
            />
          ))}
          {shown.state?.problem && <div className="error-text">{shown.state.problem}</div>}
        </div>
      </div>
      <div className="chat-foot">
        {landing && <div className="chat-question">{CHAT_QUESTION}</div>}
        {shown.state?.resume_at && (
          <QuotaWait resumeAt={shown.state.resume_at} onCancel={() => send(cancelQuotaWaitCommand(chat))} />
        )}
        {canAnswer &&
          shown.asks.map((ask) => <AskCard key={ask.ask} ask={ask} send={send} wide={wide} />)}
        <Composer
          store={store}
          runtime={runtime}
          chat={chat}
          state={shown.state}
          attached={shown.attached}
          wide={wide}
          send={send}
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
      {landing && <div className="chat-landing-rest" />}
      {rewindMessage && (
        <RewindDialog message={rewindMessage} onCancel={() => setRewinding(null)} onRewind={submitRewind} />
      )}
    </div>
  );
}
