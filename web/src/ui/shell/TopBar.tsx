import type { ReactNode } from "react";
import type { ConnectionStatus } from "../../runtime/client";
import { connectionCopy } from "../pairing/pairingState";
import { Glyph } from "../primitives/Glyph";
import type { ShellView } from "./shellViews";
import { ViewMenu } from "./ViewMenu";
import { WorkspacePicker } from "./WorkspacePicker";
import type { WorkspaceEntry } from "./workspaces";

const ATTENTION = "Attention";
const WAITING_FOR_YOU = "waiting for you";
const HIDE_SIDEBAR = "Hide sidebar";
const SHOW_SIDEBAR = "Show sidebar";
const ALL_SESSIONS = "All sessions";
const SEARCH_SESSIONS = "Search sessions";
const OPEN_SETTINGS = "Open settings";

export function TopBar({
  status,
  attentionCount,
  inboxOpen,
  onInbox,
  attentionInbox,
  collapsed,
  onCollapse,
  onAllSessions,
  onSearch,
  view,
  onView,
  usageShown,
  onUsage,
  workspaces,
  environment,
  onEnvironment,
  onTabSlot,
  mac,
  wide,
}: {
  status: ConnectionStatus;
  attentionCount: number;
  inboxOpen: boolean;
  onInbox: () => void;
  attentionInbox?: ReactNode;
  collapsed: boolean;
  onCollapse: () => void;
  onAllSessions: () => void;
  onSearch: () => void;
  view: ShellView;
  onView: (view: ShellView) => void;
  usageShown: boolean;
  onUsage: () => void;
  workspaces: readonly WorkspaceEntry[];
  environment: string | undefined;
  onEnvironment: (name: string) => void;
  onTabSlot: (slot: HTMLElement | null) => void;
  mac: boolean;
  wide: boolean;
}) {
  const connection = connectionCopy(status);
  const sidebarTitle = collapsed ? SHOW_SIDEBAR : HIDE_SIDEBAR;
  const attentionTitle = attentionCount > 0 ? `${ATTENTION}, ${attentionCount} ${WAITING_FOR_YOU}` : ATTENTION;
  return (
    <header className="top-bar">
      {wide && (
        <button
          className="top-button"
          type="button"
          title={sidebarTitle}
          aria-label={sidebarTitle}
          aria-expanded={!collapsed}
          onClick={onCollapse}
        >
          <Glyph name="menu" />
        </button>
      )}
      {(collapsed || !wide) && (
        <button className="top-button" type="button" title={ALL_SESSIONS} aria-label={ALL_SESSIONS} onClick={onAllSessions}>
          <Glyph name="grid" />
        </button>
      )}
      <button className="top-button" type="button" title={SEARCH_SESSIONS} aria-label={SEARCH_SESSIONS} onClick={onSearch}>
        <Glyph name="search" />
      </button>
      <ViewMenu view={view} mac={mac} wide={wide} usageShown={usageShown} onView={onView} onUsage={onUsage} />
      <div className="top-tabs" ref={onTabSlot} />
      <span
        className={`status-pill top-status ${connection.tone}`}
        role="status"
        aria-live="polite"
        aria-label={connection.label}
        title={connection.detail}
      >
        <span className="status-dot" />
        <span className="status-pill-label">{connection.label}</span>
      </span>
      {environment !== undefined && (
        <WorkspacePicker entries={workspaces} current={environment} wide={wide} onPick={onEnvironment} />
      )}
      {wide && (
        <button
          className="top-button"
          type="button"
          title={OPEN_SETTINGS}
          aria-label={OPEN_SETTINGS}
          aria-pressed={view === "settings"}
          onClick={() => onView("settings")}
        >
          <Glyph name="settings" />
        </button>
      )}
      <span className="top-menu">
        <button
          className="top-button top-attention"
          type="button"
          title={attentionTitle}
          aria-label={attentionTitle}
          aria-expanded={inboxOpen}
          onClick={onInbox}
        >
          <Glyph name="bell" />
          {attentionCount > 0 && <span className="notice-dot waiting" />}
        </button>
        {attentionInbox}
      </span>
    </header>
  );
}
