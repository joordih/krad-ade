import type { ConnectionStatus } from "../../runtime/client";
import { connectionCopy } from "../pairing/pairingState";
import { Icon } from "../primitives/Icon";

const ATTENTION_TITLE = "Jump to what needs attention";
const HIDE_SIDEBAR = "Hide sidebar";
const SHOW_SIDEBAR = "Show sidebar";
const REVIEW = "Review merge requests";
const CLOSE_REVIEW = "Close review";
const ARCHIVE = "Open the group's Archive";
const CLOSE_ARCHIVE = "Close Archive";
const HEALTH = "Harness health";
const CLOSE_HEALTH = "Close harness health";
const CLOUD = "Cloud runners and sessions";
const CLOSE_CLOUD = "Close cloud";
const VARIANTS = "Compare variants";
const CLOSE_VARIANTS = "Close variants";

export function TopBar({
  context,
  status,
  attentionCount,
  onJump,
  collapsed,
  onCollapse,
  reviewing,
  onReview,
  archiving,
  onArchive,
  harnessing,
  onHealth,
  clouding,
  onCloud,
  viewingVariants,
  onVariants,
  wide,
}: {
  context: string;
  status: ConnectionStatus;
  attentionCount: number;
  onJump: () => void;
  collapsed: boolean;
  onCollapse: () => void;
  reviewing: boolean;
  onReview: () => void;
  archiving: boolean;
  onArchive: () => void;
  harnessing: boolean;
  onHealth: () => void;
  clouding: boolean;
  onCloud: () => void;
  viewingVariants: boolean;
  onVariants: () => void;
  wide: boolean;
}) {
  const connection = connectionCopy(status);
  const sidebarTitle = collapsed ? SHOW_SIDEBAR : HIDE_SIDEBAR;
  return (
    <header className="top-bar">
      <div className="top-context" title={context}>
        <Icon name="layers-01" size="sm" tone="muted" />
        <span className="top-context-name">{context}</span>
      </div>
      <div className="top-actions">
        <span
          className={`status-pill ${connection.tone}`}
          role="status"
          aria-live="polite"
          title={connection.detail}
        >
          <span className="status-dot" />
          <span className="status-pill-label">{connection.label}</span>
        </span>
        {attentionCount > 0 && (
          <button
            className="top-button top-attention"
            type="button"
            title={ATTENTION_TITLE}
            aria-label={`${ATTENTION_TITLE} (${attentionCount})`}
            onClick={onJump}
          >
            <Icon name="target-02" size="sm" tone="attention" />
            <span className="attention-badge">{attentionCount}</span>
          </button>
        )}
        <button
          className="top-button"
          type="button"
          title={reviewing ? CLOSE_REVIEW : REVIEW}
          aria-label={reviewing ? CLOSE_REVIEW : REVIEW}
          aria-pressed={reviewing}
          onClick={onReview}
        >
          <Icon name="git-pull-request" size="sm" />
        </button>
        <button
          className="top-button"
          type="button"
          title={archiving ? CLOSE_ARCHIVE : ARCHIVE}
          aria-label={archiving ? CLOSE_ARCHIVE : ARCHIVE}
          aria-pressed={archiving}
          onClick={onArchive}
        >
          <Icon name="book-open-01" size="sm" />
        </button>
        <button
          className="top-button"
          type="button"
          title={harnessing ? CLOSE_HEALTH : HEALTH}
          aria-label={harnessing ? CLOSE_HEALTH : HEALTH}
          aria-pressed={harnessing}
          onClick={onHealth}
        >
          <Icon name="checkmark-circle-02" size="sm" />
        </button>
        <button
          className="top-button"
          type="button"
          title={clouding ? CLOSE_CLOUD : CLOUD}
          aria-label={clouding ? CLOSE_CLOUD : CLOUD}
          aria-pressed={clouding}
          onClick={onCloud}
        >
          <Icon name="cloud" size="sm" />
        </button>
        <button
          className="top-button"
          type="button"
          title={viewingVariants ? CLOSE_VARIANTS : VARIANTS}
          aria-label={viewingVariants ? CLOSE_VARIANTS : VARIANTS}
          aria-pressed={viewingVariants}
          onClick={onVariants}
        >
          <Icon name="workflow-square-10" size="sm" />
        </button>
        {wide && (
          <button
            className="top-button"
            type="button"
            title={sidebarTitle}
            aria-label={sidebarTitle}
            aria-pressed={collapsed}
            onClick={onCollapse}
          >
            <Icon name="sidebar-left" size="sm" />
          </button>
        )}
      </div>
    </header>
  );
}
