import { useEffect, useMemo, useState, type KeyboardEvent } from "react";
import type { Settings } from "../../protocol/Settings";
import { reloadTheme } from "../../runtime/http";
import { saveSettingsCommand, useWebhooksCommand } from "../../state/commands/settings";
import {
  nextSection,
  searchSettings,
  sectionOf,
  SETTINGS_GROUPS,
  settingsDirty,
  settingsReloadNeeded,
  webhooksChanged,
  webhooksOf,
  type SettingsSection,
  type SettingsSectionId,
} from "../../state/settings";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { messageOf, toasts } from "../../state/toasts";
import { Icon } from "../primitives/Icon";
import { AppearanceSection } from "./AppearanceSection";
import { CodeHostsRunnersSection } from "./CodeHostsRunnersSection";
import { DesktopOnlySection } from "./DesktopOnlySection";
import { GeneralSection } from "./GeneralSection";
import { HarnessesSection } from "./HarnessesSection";
import { IntegrationsSection } from "./IntegrationsSection";
import { NotificationsSection } from "./NotificationsSection";
import { WorkspaceSection } from "./WorkspaceSection";

const UNSAVED = "Unsaved changes";
const SAVED = "All changes saved";
const READ_ONLY = "Read-only: changing settings needs the admin permission";
const READ_ONLY_DETAIL = "Your session can browse these settings but cannot save them.";
const SAVE = "Save";
const DISCARD = "Discard";
const BACK = "Back";
const SAVING = "Saving…";
const NO_MATCH = "No settings match";
const SAVED_TOAST = "Settings saved";

type Props = {
  store: AppStore;
  state: AppState;
  environment: string | undefined;
  onClose: () => void;
  onOpenCloud: () => void;
  onOpenReview: () => void;
  onDirtyChange?: (dirty: boolean) => void;
};

function matches(section: SettingsSection, query: string): string[] {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [];
  return section.settings.filter((name) => {
    const lower = name.toLowerCase();
    return words.every((word) => lower.includes(word));
  });
}

export function SettingsView({ store, state, environment, onClose, onOpenCloud, onOpenReview, onDirtyChange }: Props) {
  const view = state.views[LOCAL];
  const saved = view?.snapshot?.settings;
  const [draft, setDraft] = useState<Settings | undefined>(saved);
  const [section, setSection] = useState<SettingsSectionId>("general");
  const [query, setQuery] = useState("");
  const [saving, setSaving] = useState(false);
  const canAdmin = store.client(LOCAL)?.permissions?.includes("admin") ?? false;
  const results = useMemo(() => searchSettings(query), [query]);
  const current = sectionOf(section);
  const dirty = saved !== undefined && draft !== undefined && settingsDirty(saved, draft);

  useEffect(() => {
    if (!saved) return;
    setDraft((shown) => (shown === undefined || !settingsDirty(saved, shown) ? saved : shown));
  }, [saved]);

  useEffect(() => {
    onDirtyChange?.(dirty);
  }, [dirty, onDirtyChange]);

  useEffect(() => {
    if (query.trim() === "" || results.length === 0) return;
    if (!results.some((found) => found.id === section)) setSection(results[0]!.id);
  }, [query, results, section]);

  function patch(next: Partial<Settings>): void {
    setDraft((shown) => (shown ? { ...shown, ...next } : shown));
  }

  async function save(): Promise<void> {
    if (!draft || !saved || !canAdmin || saving) return;
    setSaving(true);
    try {
      const reload = settingsReloadNeeded(saved, draft);
      const webhooks = webhooksChanged(saved, draft);
      await store.send(LOCAL, saveSettingsCommand(draft));
      if (reload) reloadTheme();
      if (webhooks) await store.send(LOCAL, useWebhooksCommand(webhooksOf(draft)));
      toasts.push({ level: "success", text: SAVED_TOAST });
    } catch (error) {
      toasts.push({ level: "error", text: messageOf(error) });
    } finally {
      setSaving(false);
    }
  }

  function onKeyDown(event: KeyboardEvent<HTMLElement>): void {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    if (!(event.target instanceof HTMLButtonElement)) return;
    event.preventDefault();
    setSection(nextSection(section, event.key === "ArrowDown" ? 1 : -1));
  }

  if (!saved || !draft) {
    return (
      <main className="main settings-main">
        <p className="settings-loading">Connecting to the runtime…</p>
      </main>
    );
  }

  return (
    <main className="main settings-main">
      <div className="settings-frame">
        <aside className="settings-nav" aria-label="Settings sections">
          <div className="settings-nav-head">
            <button className="button settings-back" type="button" onClick={onClose}>
              <Icon name="arrow-left-01" size="sm" tone="muted" />
              <span>{BACK}</span>
            </button>
            <label className="settings-search">
              <Icon name="search-01" size="sm" tone="muted" />
              <input
                type="search"
                value={query}
                placeholder="Search settings"
                aria-label="Search settings"
                onChange={(event) => setQuery(event.target.value)}
              />
            </label>
          </div>
          <div className="settings-nav-groups" onKeyDown={onKeyDown}>
            {results.length === 0 ? <p className="settings-no-match">{NO_MATCH}</p> : null}
            {SETTINGS_GROUPS.map((group) => {
              const found = results.filter((entry) => entry.group === group.id);
              if (found.length === 0) return null;
              return (
                <div className="settings-nav-group" key={group.id}>
                  <span className="settings-nav-title">{group.label}</span>
                  {found.map((entry) => {
                    const names = matches(entry, query);
                    return (
                      <button
                        key={entry.id}
                        type="button"
                        className={`settings-nav-row${entry.id === section ? " picked" : ""}`}
                        aria-current={entry.id === section ? "page" : undefined}
                        onClick={() => setSection(entry.id)}
                      >
                        <Icon name={entry.icon} size="sm" tone={entry.id === section ? "strong" : "muted"} />
                        <span className="settings-nav-label">
                          {entry.title}
                          {names.length > 0 ? <small>{names.slice(0, 4).join(" · ")}</small> : null}
                        </span>
                      </button>
                    );
                  })}
                </div>
              );
            })}
          </div>
        </aside>

        <section className="settings-pane">
          {!canAdmin ? (
            <div className="settings-readonly" role="status">
              <strong>{READ_ONLY}</strong>
              <span>{READ_ONLY_DETAIL}</span>
            </div>
          ) : null}
          <header className="settings-heading">
            <span className="settings-crumb">Settings / {current.title}</span>
            <h2>{current.title}</h2>
            <p>{current.description}</p>
          </header>
          <fieldset className="settings-fieldset" disabled={!canAdmin}>
            {section === "appearance" || section === "terminal" ? (
              <AppearanceSection part={section} settings={draft} onChange={patch} />
            ) : null}
            {section === "general" || section === "beta" ? (
              <GeneralSection part={section} settings={draft} onChange={patch} />
            ) : null}
            {section === "notifications" ? <NotificationsSection settings={draft} onChange={patch} /> : null}
            {section === "spending" || section === "worktrees" ? (
              <WorkspaceSection part={section} settings={draft} onChange={patch} />
            ) : null}
            {section === "harnesses" || section === "chat" || section === "gateway" ? (
              <HarnessesSection
                part={section}
                store={store}
                settings={draft}
                gateway={view?.snapshot?.gateway}
                onChange={patch}
              />
            ) : null}
            {section === "mcp" || section === "acp" || section === "skills" || section === "webhooks" ? (
              <IntegrationsSection
                part={section}
                store={store}
                environment={environment}
                settings={draft}
                onChange={patch}
              />
            ) : null}
            {section === "code-hosts" || section === "cloud-runners" ? (
              <CodeHostsRunnersSection
                part={section}
                store={store}
                state={state}
                settings={draft}
                onChange={patch}
                onOpenCloud={onOpenCloud}
                onOpenReview={onOpenReview}
              />
            ) : null}
            {section === "extensions" ? (
              <DesktopOnlySection state={state} settings={draft} onChange={patch} />
            ) : null}
          </fieldset>
          <footer className="settings-savebar">
            <span className={`settings-state${dirty ? " dirty" : ""}`}>
              {!canAdmin ? READ_ONLY : dirty ? UNSAVED : SAVED}
            </span>
            <button
              className="button"
              type="button"
              disabled={!dirty || !canAdmin || saving}
              onClick={() => setDraft(saved)}
            >
              {DISCARD}
            </button>
            <button
              className="button primary"
              type="button"
              disabled={!dirty || !canAdmin || saving}
              onClick={() => void save()}
            >
              {saving ? SAVING : SAVE}
            </button>
          </footer>
        </section>
      </div>
    </main>
  );
}
