import { Fragment, useMemo, useState } from "react";
import { environmentNamed } from "../../state/environments";
import {
  archiveAllows,
  archiveIsEmpty,
  archiveListing,
  archiveNote,
  ARCHIVE_NO_GROUP_TEXT,
  CLOSED_CHATS_LABEL,
  CLOSED_FROM_PREFIX,
  CLOSED_SESSIONS_LABEL,
  nowSeconds,
  type ArchiveListing,
} from "../../state/archive";
import {
  deleteArchivedChatCommand,
  deleteArchivedSessionCommand,
  reopenArchivedChatCommand,
  reopenArchivedSessionCommand,
} from "../../state/commands/archive";
import { groupsOf } from "../../state/sessions";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { ArchivedChatRow, ArchivedSessionRow } from "./ArchiveRow";

const TITLE = "Archive";
const CLOSE_LABEL = "Close Archive";
const BACK_LABEL = "Back to sessions";
const SEARCH_PLACEHOLDER = "Search archived sessions and chats…";
const NO_GROUP_DETAIL = "The Archive holds a group's closed sessions and chats. Pick a group in the sidebar, then open its Archive.";

const EMPTY_LISTING: ArchiveListing = { sessions: [], open: [], gone: [] };

export function ArchiveView({
  store,
  state,
  environment,
  group,
  onClose,
}: {
  store: AppStore;
  state: AppState;
  environment: string;
  group: number | undefined;
  onClose: () => void;
}) {
  const archive = environmentNamed(state.views[LOCAL]?.environments, environment)?.archive;
  const chosen = useMemo(
    () => groupsOf(state, environment).find((item) => item.group?.id === group)?.group,
    [state, environment, group],
  );
  const [query, setQuery] = useState("");
  const listing = useMemo(
    () => (group === undefined ? EMPTY_LISTING : archiveListing(archive, group, query)),
    [archive, group, query],
  );
  const now = nowSeconds();
  const canWrite = archiveAllows(store.client(LOCAL)?.permissions ?? []);

  function reopenSession(archived: number) {
    if (!canWrite) return;
    sendCommand(store, LOCAL, reopenArchivedSessionCommand(environment, archived));
    onClose();
  }

  function deleteSession(archived: number) {
    if (!canWrite) return;
    sendCommand(store, LOCAL, deleteArchivedSessionCommand(environment, archived));
  }

  function reopenChat(terminal: number) {
    if (!canWrite) return;
    sendCommand(store, LOCAL, reopenArchivedChatCommand(environment, terminal));
    onClose();
  }

  function deleteChat(terminal: number) {
    if (!canWrite) return;
    sendCommand(store, LOCAL, deleteArchivedChatCommand(environment, terminal));
  }

  function sections() {
    return (
      <>
        {listing.sessions.length > 0 && (
          <section className="archive-section">
            <h2 className="archive-section-title">{CLOSED_SESSIONS_LABEL}</h2>
            <div className="archive-group">
              {listing.sessions.map((entry) => (
                <Fragment key={`session-${entry.session.id}`}>
                  <ArchivedSessionRow
                    session={entry.session}
                    now={now}
                    canWrite={canWrite}
                    onReopen={() => reopenSession(entry.session.id)}
                    onDelete={() => deleteSession(entry.session.id)}
                  />
                  {entry.chats.map((loose) => (
                    <ArchivedChatRow
                      key={`chat-${loose.chat.terminal}`}
                      loose={loose}
                      now={now}
                      indented
                      canWrite={canWrite}
                      onReopen={() => reopenChat(loose.chat.terminal)}
                      onDelete={() => deleteChat(loose.chat.terminal)}
                    />
                  ))}
                </Fragment>
              ))}
            </div>
          </section>
        )}
        {listing.open.map((shelf) => (
          <section className="archive-section" key={`open-${shelf.session}`}>
            <h2 className="archive-section-title">
              {CLOSED_FROM_PREFIX}
              {shelf.name}
            </h2>
            <div className="archive-group">
              {shelf.chats.map((loose) => (
                <ArchivedChatRow
                  key={`chat-${loose.chat.terminal}`}
                  loose={loose}
                  now={now}
                  indented={false}
                  canWrite={canWrite}
                  onReopen={() => reopenChat(loose.chat.terminal)}
                  onDelete={() => deleteChat(loose.chat.terminal)}
                />
              ))}
            </div>
          </section>
        ))}
        {listing.gone.length > 0 && (
          <section className="archive-section">
            <h2 className="archive-section-title">{CLOSED_CHATS_LABEL}</h2>
            <div className="archive-group">
              {listing.gone.map((loose) => (
                <ArchivedChatRow
                  key={`gone-${loose.chat.terminal}`}
                  loose={loose}
                  now={now}
                  indented={false}
                  canWrite={canWrite}
                  onReopen={() => reopenChat(loose.chat.terminal)}
                  onDelete={() => deleteChat(loose.chat.terminal)}
                />
              ))}
            </div>
          </section>
        )}
      </>
    );
  }

  function body() {
    if (archiveIsEmpty(listing)) return <p className="archive-note">{archiveNote(query)}</p>;
    return sections();
  }

  if (!chosen) {
    return (
      <main className="main archive-main">
        <div className="archive-empty">
          <div className="archive-empty-card">
            <h2>{ARCHIVE_NO_GROUP_TEXT}</h2>
            <p className="detail">{NO_GROUP_DETAIL}</p>
            <button className="button" type="button" onClick={onClose}>
              {BACK_LABEL}
            </button>
          </div>
        </div>
      </main>
    );
  }

  return (
    <main className="main archive-main">
      <div className="archive-sheet">
        <header className="archive-head">
          <span className="archive-head-text">
            <h2 className="archive-title">{TITLE}</h2>
            <span className="archive-subtitle" title={chosen.name}>
              {chosen.name}
            </span>
          </span>
          <button className="round archive-close" type="button" title={CLOSE_LABEL} aria-label={CLOSE_LABEL} onClick={onClose}>
            <Icon name="cancel-01" size="sm" />
          </button>
        </header>
        <div className="archive-search">
          <Icon name="search-01" size="sm" tone="muted" />
          <input
            className="archive-search-input"
            value={query}
            placeholder={SEARCH_PLACEHOLDER}
            aria-label={SEARCH_PLACEHOLDER}
            autoFocus
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        <div className="archive-body" id="archive-body">
          {body()}
        </div>
      </div>
    </main>
  );
}
