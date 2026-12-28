import { useState, type CSSProperties } from "react";
import { mostUrgent } from "../../state/attention";
import { setSidebarDensityCommand } from "../../state/commands/settings";
import { kraddieGroups, kraddieSessionHidden } from "../../state/kraddies";
import { groupsOf, groupTitle, type SessionItem, type SessionPlace } from "../../state/sessions";
import { groupFoldKey, readFoldedGroups, toggleFold, writeFoldedGroups } from "../../state/shellPrefs";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { Glyph } from "../primitives/Glyph";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { BrowserMenu, type BackdropChoice } from "./BrowserMenu";
import { CloudGroupButton } from "./CloudGroupButton";
import { startSession } from "./newSession";
import { ProjectHead } from "./ProjectHead";
import { noticeOf, SessionList } from "./SessionList";
import { SidebarDivider } from "./SidebarDivider";
import { useSidebarWidth } from "./useSidebarWidth";

const CLOUD_FOLD = "cloud";
const ARCHIVE = "Archive";
const HOME = "Home";
const SEARCH = "Search sessions";
const NEW_SESSION = "New session";
const NO_SESSIONS = "No sessions";
const NO_GROUPS = "No group in this environment yet.";
const SIDEBAR_LABEL = "Sessions";

export function Sidebar({
  store,
  state,
  environment,
  home,
  selected,
  onHome,
  onSearch,
  onNewSession,
  onSelect,
  onArchive,
  backdrop,
  wide,
}: {
  store: AppStore;
  state: AppState;
  environment: string;
  home: boolean;
  selected: SessionPlace | undefined;
  onHome: () => void;
  onSearch: () => void;
  onNewSession: () => void;
  onSelect: (selected: SessionPlace | undefined, terminal?: number) => void;
  onArchive: (group: number) => void;
  backdrop: BackdropChoice;
  wide: boolean;
}) {
  const [folded, setFolded] = useState(() => readFoldedGroups());
  const { width, resize, settle } = useSidebarWidth();
  const groups = groupsOf(state, environment);
  const kraddies = kraddieGroups(state, environment);
  const list = { store, state, selected, wide, onSelect };
  const settings = state.views[LOCAL]?.snapshot?.settings;
  const density = settings?.sidebar?.density ?? "normal";

  function toggleDensity() {
    if (settings) sendCommand(store, LOCAL, setSidebarDensityCommand(settings, density === "compact" ? "normal" : "compact"));
  }

  function fold(key: string) {
    const next = toggleFold(folded, key);
    setFolded(next);
    writeFoldedGroups(next);
  }

  function urgent(items: readonly SessionItem[]) {
    return mostUrgent(items.map((item) => noticeOf(state, item)).filter((kind) => kind !== undefined));
  }

  function sessions(items: readonly SessionItem[]) {
    return (
      <div className="project-sessions">
        {items.length > 0 ? <SessionList {...list} items={items} /> : <p className="project-empty">{NO_SESSIONS}</p>}
      </div>
    );
  }

  return (
    <nav
      className={`sidebar ${density}`}
      aria-label={SIDEBAR_LABEL}
      style={wide ? ({ "--krad-sidebar-w": `${width}px` } as CSSProperties) : undefined}
    >
      <div className="sidebar-actions">
        {wide && (
          <button className={home ? "sidebar-action selected" : "sidebar-action"} type="button" aria-pressed={home} onClick={onHome}>
            <Glyph name="grid" />
            <span className="sidebar-action-label">{HOME}</span>
          </button>
        )}
        <button className="sidebar-action" type="button" onClick={onSearch}>
          <Glyph name="search" />
          <span className="sidebar-action-label">{SEARCH}</span>
        </button>
        <button className="sidebar-action" type="button" onClick={onNewSession}>
          <Glyph name="new-session" />
          <span className="sidebar-action-label">{NEW_SESSION}</span>
        </button>
      </div>
      <div className="sidebar-rows">
        {kraddies.map((group) => {
          const key = groupFoldKey(environment, `kraddie:${group.id}`);
          return (
            <section key={key} className="project">
              <ProjectHead
                name={group.name}
                folded={folded.has(key)}
                count={group.sessions.length}
                notice={urgent(group.sessions)}
                onToggle={() => fold(key)}
              >
                <Icon name="kraddie" size="sm" tone="muted" />
              </ProjectHead>
              {!folded.has(key) && sessions(group.sessions)}
            </section>
          );
        })}
        {groups.map(({ group, cloud, sessions: items }) => {
          const key = groupFoldKey(environment, cloud ? CLOUD_FOLD : group?.id);
          const shown = items.filter((item) => !kraddieSessionHidden(state, item));
          return (
            <section key={key} className="project">
              <ProjectHead
                name={groupTitle({ group, cloud })}
                folded={folded.has(key)}
                count={shown.length}
                notice={urgent(shown)}
                onToggle={() => fold(key)}
              >
                {group?.worktree && (
                  <span className="project-branch" title={group.worktree.branch}>
                    <Icon name="git-branch" size="xs" />
                    <span className="project-branch-name">{group.worktree.branch}</span>
                  </span>
                )}
                {group && (
                  <span className="project-tools">
                    <CloudGroupButton store={store} state={state} environment={environment} group={group} wide={wide} />
                    <button
                      className="row-tool"
                      title={ARCHIVE}
                      aria-label={`${ARCHIVE} of ${group.name}`}
                      onClick={() => onArchive(group.id)}
                    >
                      <Icon name="book-open-01" size="sm" />
                    </button>
                    <button
                      className="row-tool"
                      title={NEW_SESSION}
                      aria-label={`${NEW_SESSION} in ${group.name}`}
                      onClick={() => startSession(store, state, environment, group.id, onSelect)}
                    >
                      <Glyph name="add" />
                    </button>
                  </span>
                )}
              </ProjectHead>
              {!folded.has(key) && sessions(shown)}
            </section>
          );
        })}
        {groups.length === 0 && kraddies.length === 0 && <p className="sidebar-empty">{NO_GROUPS}</p>}
      </div>
      <BrowserMenu store={store} density={density} onToggleDensity={toggleDensity} backdrop={backdrop} wide={wide} />
      {wide && <SidebarDivider width={width} onResize={resize} onSettled={settle} />}
    </nav>
  );
}
