import type { ConnectionStatus } from "../../runtime/client";
import { connectionCopy } from "../pairing/pairingState";
import { Icon } from "../primitives/Icon";

const ATTENTION_TITLE = "Jump to what needs attention";
const HIDE_SIDEBAR = "Hide sidebar";
const SHOW_SIDEBAR = "Show sidebar";
const REVIEW = "Review merge requests";
const CLOSE_REVIEW = "Close review";

export function TopBar({
  context,
  status,
  attentionCount,
  onJump,
  collapsed,
  onCollapse,
  reviewing,
  onReview,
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
