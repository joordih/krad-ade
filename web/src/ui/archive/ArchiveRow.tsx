import type { ArchivedSession } from "../../protocol/ArchivedSession";
import type { LooseChat } from "../../protocol/LooseChat";
import { archivedChatDetail, archivedSessionDetail } from "../../state/archive";
import { Icon } from "../primitives/Icon";
import { sessionHueClass, sessionIcon } from "../sidebar/sessionLook";

export const REOPEN_LABEL = "Reopen";
export const DELETE_LABEL = "Delete for good";

function ArchiveRow({
  icon,
  tone,
  hue,
  title,
  detail,
  indented,
  canWrite,
  onReopen,
  onDelete,
}: {
  icon: string;
  tone?: "muted" | "subtle";
  hue?: string;
  title: string;
  detail: string;
  indented: boolean;
  canWrite: boolean;
  onReopen: () => void;
  onDelete: () => void;
}) {
  return (
    <div className={`archive-row${indented ? " indented" : ""}`}>
      <span className={`archive-row-icon${hue ? ` ${hue}` : ""}`}>
        <Icon name={icon} size="sm" tone={hue ? undefined : tone} />
      </span>
      <span className="archive-row-text">
        <span className="archive-row-title" title={title}>
          {title}
        </span>
        <span className="archive-row-detail">{detail}</span>
      </span>
      {canWrite && (
        <span className="archive-actions">
          <button className="archive-reopen" type="button" title={REOPEN_LABEL} onClick={onReopen}>
            <Icon name="arrow-turn-backward" size="sm" />
            {REOPEN_LABEL}
          </button>
          <button
            className="round archive-delete"
            type="button"
            title={DELETE_LABEL}
            aria-label={DELETE_LABEL}
            onClick={onDelete}
          >
            <Icon name="cancel-01" size="sm" />
          </button>
        </span>
      )}
    </div>
  );
}

export function ArchivedSessionRow({
  session,
  now,
  canWrite,
  onReopen,
  onDelete,
}: {
  session: ArchivedSession;
  now: number;
  canWrite: boolean;
  onReopen: () => void;
  onDelete: () => void;
}) {
  return (
    <ArchiveRow
      icon={sessionIcon(session.look?.icon)}
      tone="muted"
      hue={sessionHueClass(session.look?.color)}
      title={session.name}
      detail={archivedSessionDetail(session, now)}
      indented={false}
      canWrite={canWrite}
      onReopen={onReopen}
      onDelete={onDelete}
    />
  );
}

export function ArchivedChatRow({
  loose,
  now,
  indented,
  canWrite,
  onReopen,
  onDelete,
}: {
  loose: LooseChat;
  now: number;
  indented: boolean;
  canWrite: boolean;
  onReopen: () => void;
  onDelete: () => void;
}) {
  return (
    <ArchiveRow
      icon="bubble-chat"
      tone="subtle"
      title={loose.chat.title}
      detail={archivedChatDetail(loose, now)}
      indented={indented}
      canWrite={canWrite}
      onReopen={onReopen}
      onDelete={onDelete}
    />
  );
}
