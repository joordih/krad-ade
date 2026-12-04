import type { ReactNode } from "react";
import type { ConnectionStatus } from "../../runtime/client";
import { connectionCopy } from "../pairing/pairingState";
import { Icon } from "../primitives/Icon";
import { BackdropMenu } from "./BackdropMenu";
import { SHELL_SECTIONS, type ShellSectionView, type ShellView } from "./shellViews";

const ATTENTION_TITLE = "Jump to what needs attention";
const INBOX_TITLE = "Agents waiting for you";
const HIDE_SIDEBAR = "Hide sidebar";
const SHOW_SIDEBAR = "Show sidebar";
const TOGGLE_PANEL_TITLE = "Files and terminals";

export function TopBar({
  context,
  status,
  attentionCount,
  onJump,
  inboxOpen,
  onInbox,
  attentionInbox,
  collapsed,
  onCollapse,
  view,
  onView,
  wide,
  backdropImage,
  onBackdropChoose,
  onBackdropClear,
  panelOpen,
  onPanel,
}: {
  context: string;
  status: ConnectionStatus;
  attentionCount: number;
  onJump: () => void;
  inboxOpen: boolean;
  onInbox: () => void;
  attentionInbox?: ReactNode;
  collapsed: boolean;
  onCollapse: () => void;
  view: ShellView;
  onView: (view: ShellSectionView) => void;
  wide: boolean;
  backdropImage?: string;
  onBackdropChoose: (file: File) => void;
  onBackdropClear: () => void;
  panelOpen: boolean;
  onPanel: () => void;
}) {
  const connection = connectionCopy(status);
  const sidebarTitle = collapsed ? SHOW_SIDEBAR : HIDE_SIDEBAR;
  return (
    <header className="top-bar">
      <div className="top-context" title={context}>
        <Icon name="layers-01" size="sm" tone="muted" />
        <span className="top-context-name">{context}</span>
      </div>
      <span
        className={`status-pill ${connection.tone}`}
        role="status"
        aria-live="polite"
        aria-label={connection.label}
        title={connection.detail}
      >
        <span className="status-dot" />
        <span className="status-pill-label">{connection.label}</span>
      </span>
      <div className="top-actions">
        <button
          className="top-button top-inbox"
          type="button"
          title={INBOX_TITLE}
          aria-label={INBOX_TITLE}
          aria-pressed={inboxOpen}
          onClick={onInbox}
        >
          <Icon name="notification-01" size="sm" tone={attentionCount > 0 ? "attention" : undefined} />
        </button>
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
        {view === "sessions" && (
          <button
            className="top-button"
            type="button"
            title={TOGGLE_PANEL_TITLE}
            aria-label={TOGGLE_PANEL_TITLE}
            aria-pressed={panelOpen}
            onClick={onPanel}
          >
            <Icon name="sidebar-right" size="sm" />
          </button>
        )}
        <BackdropMenu image={backdropImage} wide={wide} onChoose={onBackdropChoose} onClear={onBackdropClear} />
        {SHELL_SECTIONS.map((section) => {
          const active = view === section.view;
          const title = active ? section.close : section.open;
          return (
            <button
              key={section.view}
              className="top-button"
              type="button"
              title={title}
              aria-label={title}
              aria-pressed={active}
              onClick={() => onView(section.view)}
            >
              <Icon name={section.icon} size="sm" />
            </button>
          );
        })}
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
        {attentionInbox}
      </div>
    </header>
  );
}
