import { useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { Discussion } from "../../protocol/Discussion";
import type { User } from "../../protocol/User";
import {
  discussionComments,
  initials,
  shortTime,
  threadExcerpt,
  threadResolved,
  type ThreadPlacement,
} from "../../state/review";
import { Icon } from "../primitives/Icon";

const RESOLVED = "Resolved";
const REPLY = "Reply…";
const RESOLVE = "Resolve thread";
const RESOLVED_TITLE = "Resolved thread";
const REMARK_PLUGINS = [remarkGfm];

export function ReviewThread({
  discussion,
  placement,
  expanded,
  onToggle,
  onReply,
  onResolve,
  canWrite,
  wide,
}: {
  discussion: Discussion;
  placement: ThreadPlacement | undefined;
  expanded: boolean;
  onToggle: () => void;
  onReply: (body: string) => void;
  onResolve: () => void;
  canWrite: boolean;
  wide: boolean;
}) {
  const [reply, setReply] = useState("");
  const resolved = threadResolved(discussion);
  const notes = discussionComments(discussion);

  if (resolved && !expanded) {
    return (
      <button className="review-thread compact" type="button" title={RESOLVED_TITLE} onClick={onToggle}>
        <Icon name="checkmark-circle-02" size="sm" tone="muted" />
        <span className="review-thread-summary">
          {`${RESOLVED} · "${threadExcerpt(discussion)}" · @${notes[0]?.author.username ?? "unknown"}`}
        </span>
        <Icon name="arrow-down-01" size="xs" tone="muted" />
      </button>
    );
  }

  function send() {
    const body = reply.trim();
    if (body === "") return;
    onReply(body);
    setReply("");
  }

  return (
    <article className="review-thread">
      {placement && (
        <div className="review-thread-place">
          <Icon name="file-01" size="xs" tone="muted" />
          <span>{`${placement.path}:${placement.lineNumber}`}</span>
          {resolved && <span className="review-tag">{RESOLVED}</span>}
        </div>
      )}
      <div className="review-notes">
        {notes.map((note) => (
          <div key={note.id} className="review-note">
            <span className="review-avatar" title={note.author.name}>
              {initials(note.author.name || note.author.username)}
            </span>
            <div className="review-note-main">
              <div className="review-note-head">
                <span className="review-note-author">{`@${note.author.username}`}</span>
                <span className="review-note-time">{shortTime(note.created_at)}</span>
              </div>
              <div className="review-markdown">
                <Markdown remarkPlugins={REMARK_PLUGINS}>{note.body}</Markdown>
              </div>
            </div>
          </div>
        ))}
      </div>
      {canWrite && (
        <div className="review-thread-actions">
          <input
            className="review-reply"
            value={reply}
            placeholder={REPLY}
            aria-label={REPLY}
            onChange={(event) => setReply(event.target.value)}
            onKeyDown={(event) => {
              if (!wide || event.key !== "Enter" || event.nativeEvent.isComposing) return;
              event.preventDefault();
              send();
            }}
          />
          {reply.trim() !== "" && (
            <button className="button" type="button" onClick={send}>
              Reply
            </button>
          )}
          <button className="button" type="button" onClick={onResolve}>
            {RESOLVE}
          </button>
        </div>
      )}
    </article>
  );
}

export function AuthorBadge({ user }: { user: User }) {
  return (
    <span className="review-author" title={user.name}>
      <span className="review-avatar small">{initials(user.name || user.username)}</span>
      <span>{`@${user.username}`}</span>
    </span>
  );
}
