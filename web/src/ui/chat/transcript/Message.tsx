import { useState, type ReactNode } from "react";
import type { AskAnswer } from "../../../protocol/AskAnswer";
import type { ChatMessage } from "../../../protocol/ChatMessage";
import type { PendingAsk } from "../../../protocol/PendingAsk";
import type { AppStore, RuntimeKey } from "../../../state/store";
import type { WorkerItem } from "../../../state/workers";
import { workerCardSpots, type SpawnSource } from "../../../state/workerSpawns";
import { Icon } from "../../primitives/Icon";
import { WorkerCard } from "../../workers/WorkerCard";
import { CopyButton } from "../CopyButton";
import { Mark } from "../marks";
import { AnswerText } from "./AnswerText";
import { Checklist } from "./Checklist";
import { ToolGroup } from "./ToolGroup";
import { blocksOf, oneLine, verdictLabel, type Block } from "./tools";
import { UserMentions } from "./UserMentions";

const BOOKMARK = "Bookmark message";
const UNBOOKMARK = "Remove bookmark";
const REWIND = "Edit and send again";
const COPY_REPLY = "Copy reply";
const THINKING = "Thinking";

export type WorkerView = {
  spawns: SpawnSource;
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
      <button className="fold-head" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className="fold-label">{THINKING}</span>
        <Mark name="chevron-right" />
      </button>
      {open && (
        <div className="fold">
          <div className="thought-text">{text}</div>
        </div>
      )}
    </div>
  );
}

function BlockView({
  block,
  live,
  outputs,
  hidden,
  focusCall,
}: {
  block: Block;
  live: boolean;
  outputs: ChatMessage["tool_outputs"];
  hidden?: ReadonlySet<string>;
  focusCall?: string;
}) {
  if (block.kind === "tools") return <ToolGroup calls={block.calls} outputs={outputs} hidden={hidden} focusCall={focusCall} />;
  const part = block.part;
  if ("text" in part) return <AnswerText text={part.text} live={live} />;
  if ("thinking" in part) return <Thinking text={part.thinking} />;
  return (
    <div className="ask-outcome" title={part.ask.subject}>
      <span className="ask-outcome-verdict">{verdictLabel(part.ask.verdict)}</span>
      <span className="ask-outcome-subject">{oneLine(part.ask.subject)}</span>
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
  const actions = onBookmark && !message.running && (
    <div className="message-actions">
      {message.speaker === "assistant" && message.text && <CopyButton label={COPY_REPLY} text={message.text} />}
      {message.speaker === "user" && canRewind && message.rewind && onRewind && (
        <button className="message-action" title={REWIND} aria-label={REWIND} onClick={onRewind}>
          <Mark name="edit" />
        </button>
      )}
      <button
        className="message-action"
        title={bookmarked ? UNBOOKMARK : BOOKMARK}
        aria-label={bookmarked ? UNBOOKMARK : BOOKMARK}
        aria-pressed={bookmarked}
        onClick={onBookmark}
      >
        <Icon name="bookmark-02" size="sm" tone={bookmarked ? "attention" : "muted"} />
      </button>
    </div>
  );

  if (message.speaker === "user")
    return (
      <div className={classes.join(" ")} data-message-index={index}>
        <div className="user-bubble">
          <UserMentions store={store} runtime={runtime} mentions={message.mentions} />
          {message.text && <div className="user-text">{message.text}</div>}
        </div>
        {actions}
      </div>
    );

  const spots = worker ? workerCardSpots(message, worker.spawns) : [];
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
        live={message.running && index === blocks.length - 1}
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
      </div>
      {actions}
    </div>
  );
}
