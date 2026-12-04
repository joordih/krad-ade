import type { AskAnswer } from "../../protocol/AskAnswer";
import type { PendingAsk } from "../../protocol/PendingAsk";
import {
  ANSWER_IN_SESSION_LABEL,
  CLOSED_LABEL,
  MORE_PREFIX,
  MORE_SUFFIX,
  NEEDS_YOU_LABEL,
  WORKER_LABEL,
  askChoices,
  askPhrase,
  hasChoices,
  type WorkerItem,
} from "../../state/workers";
import { Icon } from "../primitives/Icon";
import { statusLook } from "../sidebar/sessionDetail";

const WORKER_ICON = "workflow-square-10";
const CLOSED_ICON = "tick-02";
const ASK_ICON = "square-lock-02";
const OPEN_ICON = "arrow-right-01";
const REOPEN_ICON = "refresh";
const STOP_ICON = "stop-circle";
const REMOVE_ICON = "git-branch";

export function WorkerCard({
  item,
  canDrive,
  canAnswer,
  more,
  hasWorktree,
  onOpen,
  onReopen,
  onStop,
  onRemoveWorktree,
  onAnswer,
}: {
  item: WorkerItem;
  canDrive: boolean;
  canAnswer: boolean;
  more: number;
  hasWorktree: boolean;
  onOpen: (item: WorkerItem) => void;
  onReopen: (item: WorkerItem) => void;
  onStop: (item: WorkerItem) => void;
  onRemoveWorktree: (item: WorkerItem) => void;
  onAnswer: (ask: PendingAsk, answer: AskAnswer) => void;
}) {
  const status = item.shownState ? statusLook(item.shownState) : undefined;
  const phrase = item.ask ? askPhrase(item.ask) : "";
  const choices = item.ask ? askChoices(item.ask) : [];
  return (
    <article className={item.needsYou ? "worker-card needs-you" : "worker-card"}>
      <button className="worker-head" onClick={() => onOpen(item)} aria-label={`${WORKER_LABEL}: ${item.task}`}>
        <Icon name={WORKER_ICON} size="sm" tone="muted" />
        <span className="worker-title">{WORKER_LABEL}</span>
        <span className="worker-task">{item.task}</span>
        {item.needsYou && <span className="worker-needs">{NEEDS_YOU_LABEL}</span>}
        {item.spent && <span className="worker-spent">{item.spent}</span>}
        {status ? (
          <Icon name={status.icon} size="xs" tone={status.tone} spins={status.spins} />
        ) : (
          <Icon name={CLOSED_ICON} size="xs" tone="muted" />
        )}
        <Icon name="arrow-right-01" size="xs" tone="muted" />
      </button>
      {item.ask && (
        <div className="worker-ask">
          <div className="worker-ask-phrase">
            <Icon name={ASK_ICON} size="xs" tone="attention" />
            <span>{phrase}</span>
            {more > 0 && (
              <span className="worker-ask-more">
                {MORE_PREFIX}
                {more}
                {MORE_SUFFIX}
              </span>
            )}
          </div>
          <div className="worker-ask-choices">
            {hasChoices(item.ask) &&
              choices.map((choice) => (
                <button
                  key={choice.label}
                  className={choice.rejecting ? "button worker-choice reject" : "button worker-choice"}
                  disabled={!canAnswer}
                  onClick={() => item.ask && onAnswer(item.ask, choice.answer)}
                >
                  {choice.label}
                </button>
              ))}
            {!hasChoices(item.ask) && (
              <button className="button worker-choice" disabled={!canAnswer} onClick={() => onOpen(item)}>
                {ANSWER_IN_SESSION_LABEL}
              </button>
            )}
          </div>
        </div>
      )}
      {item.open && !item.ask && item.activity && <p className="worker-activity">{item.activity}</p>}
      {!item.open && <p className="worker-activity">{CLOSED_LABEL}</p>}
      <div className="worker-actions">
        {item.open ? (
          <>
            <button className="worker-action" onClick={() => onOpen(item)}>
              <Icon name={OPEN_ICON} size="xs" tone="muted" />
              Open
            </button>
            {canDrive && (
              <button className="worker-action" onClick={() => onStop(item)}>
                <Icon name={STOP_ICON} size="xs" tone="error" />
                Stop
              </button>
            )}
          </>
        ) : (
          item.reopenable && (
            <button className="worker-action" disabled={!canDrive} onClick={() => onReopen(item)}>
              <Icon name={REOPEN_ICON} size="xs" tone="muted" />
              Reopen
            </button>
          )
        )}
        {!item.open && hasWorktree && canDrive && (
          <button className="worker-action" onClick={() => onRemoveWorktree(item)}>
            <Icon name={REMOVE_ICON} size="xs" tone="error" />
            Remove worktree
          </button>
        )}
      </div>
    </article>
  );
}
