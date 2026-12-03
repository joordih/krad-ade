import { useState, type ReactNode } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { AskAnswer } from "../../../protocol/AskAnswer";
import type { ChatMessage } from "../../../protocol/ChatMessage";
import type { PendingAsk } from "../../../protocol/PendingAsk";
import type { AppStore, RuntimeKey } from "../../../state/store";
import { workerCardSpots, type WorkerItem } from "../../../state/workers";
import { Icon } from "../../primitives/Icon";
import { WorkerCard } from "../../workers/WorkerCard";
import { Checklist } from "./Checklist";
import { ToolGroup } from "./ToolGroup";
import { blocksOf, type Block } from "./tools";
import { UserMentions } from "./UserMentions";

const REMARK_PLUGINS = [remarkGfm];
const BOOKMARK = "Bookmark message";
const UNBOOKMARK = "Remove bookmark";
const REWIND = "Edit and send again";

export type WorkerView = {
  items: WorkerItem[];
  canDrive: boolean;
  canAnswer: boolean;
  moreOf: (item: WorkerItem) => number;
  hasWorktree: (item: WorkerItem) => boolean;
  onOpen: (item: WorkerItem) => void;
  onReopen: (item: WorkerItem) => void;
  onStop: (item: WorkerItem) => void;
  onRemoveWorktree: (item: WorkerItem) => void;
  onAnswer: (ask: PendingAsk, answer: AskAnswer) => void;
};

function Thinking({ text }: { text: string }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="thought">
      <button className="thinking" aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name="idea-01" size="sm" />
        Thinking
        <Icon name={open ? "arrow-up-01" : "arrow-down-01"} size="sm" />
      </button>
      {open && <div className="thought-text">{text}</div>}
    </div>
  );
}

function BlockView({
  block,
  running,
  outputs,
  hidden,
  focusCall,
}: {
  block: Block;
  running: boolean;
  outputs: ChatMessage["tool_outputs"];
  hidden?: ReadonlySet<string>;
  focusCall?: string;
}) {
  if (block.kind === "tools") return <ToolGroup calls={block.calls} outputs={outputs} running={running} hidden={hidden} focusCall={focusCall} />;
  const part = block.part;
  if ("text" in part) {
    return (
      <div className="answer">
        <Markdown remarkPlugins={REMARK_PLUGINS}>{part.text}</Markdown>
      </div>
    );
  }
  if ("thinking" in part) return <Thinking text={part.thinking} />;
  return (
    <div className="tool-head settled">
      <Icon name="checkmark-circle-02" size="sm" tone="muted" />
      <span className="tool-label">{part.ask.subject}</span>
    </div>
  );
}

function WorkerCards({ worker, items }: { worker: WorkerView; items: WorkerItem[] }) {
  return (
    <>
      {items.map((item) => (
        <WorkerCard
          key={item.terminal}
          item={item}
          canDrive={worker.canDrive}
          canAnswer={worker.canAnswer}
          more={worker.moreOf(item)}
          hasWorktree={worker.hasWorktree(item)}
          onOpen={worker.onOpen}
          onReopen={worker.onReopen}
          onStop={worker.onStop}
          onRemoveWorktree={worker.onRemoveWorktree}
          onAnswer={worker.onAnswer}
        />
      ))}
    </>
  );
}

export function Message({
  message,
  store,
  runtime,
  worker,
  index,
  active = false,
  focusCall,
  bookmarked = false,
  canRewind = false,
  onBookmark,
  onRewind,
}: {
  message: ChatMessage;
  store: AppStore;
  runtime: RuntimeKey;
  worker?: WorkerView;
  index?: number;
  active?: boolean;
  focusCall?: string;
  bookmarked?: boolean;
  canRewind?: boolean;
  onBookmark?: () => void;
  onRewind?: () => void;
}) {
  const classes = ["message", message.speaker];
  if (active) classes.push("search-active");
  if (bookmarked) classes.push("bookmarked");
  const actions = onBookmark && (
    <div className={bookmarked ? "message-actions marked" : "message-actions"}>
      <button
        className="message-action"
        title={bookmarked ? UNBOOKMARK : BOOKMARK}
        aria-label={bookmarked ? UNBOOKMARK : BOOKMARK}
        aria-pressed={bookmarked}
        onClick={onBookmark}
      >
        <Icon name="bookmark-02" size="xs" tone={bookmarked ? "attention" : "muted"} />
      </button>
      {message.speaker === "user" && canRewind && message.rewind && onRewind && (
        <button className="message-action" title={REWIND} aria-label={REWIND} onClick={onRewind}>
          <Icon name="pencil-edit-01" size="xs" tone="muted" />
        </button>
      )}
    </div>
  );

  if (message.speaker === "user")
    return (
      <div className={classes.join(" ")} data-message-index={index}>
        <div className="user-message">
          {message.text && <div className="user-bubble">{message.text}</div>}
          <UserMentions store={store} runtime={runtime} mentions={message.mentions} />
        </div>
        {actions}
      </div>
    );

  const spots = worker ? workerCardSpots(message, worker.items) : [];
  const hidden = new Set(spots.map((spot) => spot.call.id).filter((id): id is string => typeof id === "string"));
  const blocks = blocksOf(message.parts);
  const rendered: ReactNode[] = [];
  let next = 0;
  blocks.forEach((block, index) => {
    const before: WorkerItem[] = [];
    let spot = spots[next];
    while (spot && spot.at <= block.at) {
      before.push(spot.item);
      next += 1;
      spot = spots[next];
    }
    if (before.length > 0) rendered.push(<WorkerCards key={`workers-${block.at}`} worker={worker as WorkerView} items={before} />);
    if (block.kind === "tools" && block.calls.every((call) => call.id != null && hidden.has(call.id))) return;
    rendered.push(
      <BlockView
        key={block.at}
        block={block}
        running={message.running && index === blocks.length - 1}
        outputs={message.tool_outputs}
        hidden={hidden}
        focusCall={focusCall}
      />,
    );
  });
  const rest = spots.slice(next).map((spot) => spot.item);
  if (rest.length > 0) rendered.push(<WorkerCards key="workers-last" worker={worker as WorkerView} items={rest} />);
  return (
    <div className={classes.join(" ")} data-message-index={index}>
      <div className="assistant">
        {rendered}
        {message.checklist && message.checklist.items.length > 0 && <Checklist checklist={message.checklist} />}
        {message.error && <div className="error-text">{message.error}</div>}
        {message.running && message.parts.length === 0 && (
          <div className="tool-head running">
            <Icon name="loading-03" size="sm" tone="muted" />
            <span className="tool-label">Working…</span>
          </div>
        )}
      </div>
      {actions}
    </div>
  );
}
