import type { AttentionTarget } from "../../protocol/AttentionTarget";
import { setSidebarDensityCommand } from "../../state/commands/settings";
import { kraddieGroups, kraddieSessionHidden } from "../../state/kraddies";
import { environmentNames, groupsOf, type SessionPlace } from "../../state/sessions";
import { LOCAL, type AppState, type AppStore, type RuntimeKey } from "../../state/store";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { CloudGroupButton } from "./CloudGroupButton";
import { startSession } from "./newSession";
import { SessionList } from "./SessionList";
import { SidebarHead } from "./SidebarHead";

const CLOUD_GROUP = "Cloud";
const ARCHIVE = "Archive";

export function Sidebar({
  store,
  state,
  environment,
  onEnvironment,
  selected,
  onSelect,
  onJump,
  onOpenTarget,
  onArchive,
  attentionCount,
  wide,
}: {
  store: AppStore;
  state: AppState;
  environment: string;
  onEnvironment: (name: string) => void;
  selected: SessionPlace | undefined;
  onSelect: (selected: SessionPlace | undefined, terminal?: number) => void;
  onJump: () => void;
  onOpenTarget: (runtime: RuntimeKey, target: AttentionTarget) => void;
  onArchive: (group: number) => void;
  attentionCount: number;
  wide: boolean;
}) {
  const groups = groupsOf(state, environment);
  const kraddies = kraddieGroups(state, environment);
  const list = { store, state, selected, wide, onSelect };
  const settings = state.views[LOCAL]?.snapshot?.settings;
  const density = settings?.sidebar?.density ?? "normal";

  function toggleDensity() {
    if (settings) sendCommand(store, LOCAL, setSidebarDensityCommand(settings, density === "compact" ? "normal" : "compact"));
  }

  function newSessionIn(group: number) {
    startSession(store, state, environment, group, onSelect);
  }

  return (
    <nav className={`sidebar ${density}`}>
      <SidebarHead
        store={store}
        state={state}
        environment={environment}
        environments={environmentNames(state)}
        onEnvironment={onEnvironment}
        attentionCount={attentionCount}
        onJump={onJump}
        onOpenTarget={onOpenTarget}
        density={density}
        onToggleDensity={toggleDensity}
        wide={wide}
      />
      {kraddies.length > 0 && (
        <section className="kraddie-section">
          <div className="kraddie-head">
            <Icon name="kraddie" size="sm" />
            <span>Kraddies</span>
          </div>
          {kraddies.map((group) => (
            <div key={group.id} className="kraddie-group">
              <div className="kraddie-name">{group.name}</div>
              <SessionList {...list} items={group.sessions} indent />
            </div>
          ))}
        </section>
      )}
      {groups.map(({ group, sessions }) => (
        <section key={group?.id ?? CLOUD_GROUP}>
          <div className="group-head">
            <span className="group-name">{group?.name ?? CLOUD_GROUP}</span>
            {group?.worktree && (
              <span className="branch">
                <Icon name="git-branch" size="sm" />
                {group.worktree.branch}
              </span>
            )}
            {group && (
              <CloudGroupButton store={store} state={state} environment={environment} group={group} wide={wide} />
            )}
            {group && (
              <button
                className="round group-archive"
                title={ARCHIVE}
                aria-label={`${ARCHIVE} of ${group.name}`}
                onClick={() => onArchive(group.id)}
              >
                <Icon name="book-open-01" size="sm" />
              </button>
            )}
            {group && (
              <button
                className="round group-add"
                title="New session"
                aria-label={`New session in ${group.name}`}
                onClick={() => newSessionIn(group.id)}
              >
                <Icon name="add-01" size="sm" />
              </button>
            )}
          </div>
          <SessionList {...list} items={sessions.filter((item) => !kraddieSessionHidden(state, item))} />
        </section>
      ))}
      {groups.length === 0 && kraddies.length === 0 && <p className="sidebar-empty">No group in this environment yet.</p>}
    </nav>
  );
}
