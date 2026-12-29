import type { AttentionKind } from "../../protocol/AttentionKind";
import { renameSessionCommand } from "../../state/commands/sessions";
import { openSidePanel } from "../../state/sidePanel";
import { LOCAL, type AppStore } from "../../state/store";
import type { PaneAxis } from "../../state/panes";
import { Glyph } from "../primitives/Glyph";
import { MenuItem, MenuSeparator, MenuSurface, MenuTrigger, useMenu } from "../primitives/Menu";
import { RenameField, useRename } from "../primitives/RenameField";
import { sendCommand } from "../primitives/send";
import { closeSession, type ClosingSession } from "../sidebar/closeSession";
import { noticeDot } from "../sidebar/sessionDetail";
import { badgeInitial, sessionTitle } from "./sessionTitle";
import { FILES_LABEL, SPLIT_DOWN, SPLIT_RIGHT } from "./tabLabels";

const BACK = "Back to sessions";
const SESSION_ACTIONS = "Session actions";
const SEPARATOR = "/";

export type SessionLinks = {
  onNewSession: () => void;
  onArchive: (group: number) => void;
  onVariants: () => void;
};

export function SessionHeader({
  store,
  item,
  group,
  notice,
  links,
  canSplit,
  wide,
  filesShown,
  filesHint,
  onBack,
  onFiles,
  onSplit,
}: {
  store: AppStore;
  item: ClosingSession;
  group: { id: number; name: string } | undefined;
  notice: AttentionKind | undefined;
  links: SessionLinks;
  canSplit: boolean;
  wide: boolean;
  filesShown: boolean;
  filesHint: string;
  onBack: () => void;
  onFiles: () => void;
  onSplit: (axis: PaneAxis) => void;
}) {
  const menu = useMenu();
  const { runtime, environment, session } = item;
  const title = sessionTitle(session);
  const dot = noticeDot(notice);
  const rename = useRename((draft) => {
    if (draft.trim() !== session.name) sendCommand(store, runtime, renameSessionCommand(environment, session.id, draft));
  });
  return (
    <header className="session-header">
      {!wide && (
        <button className="round" type="button" title={BACK} aria-label={BACK} onClick={onBack}>
          <Glyph name="back" />
        </button>
      )}
      {group && <span className="session-badge" aria-hidden="true">{badgeInitial(group.name)}</span>}
      {group && wide && (
        <>
          <span className="session-group">{group.name}</span>
          <span className="session-separator" aria-hidden="true">{SEPARATOR}</span>
        </>
      )}
      {rename.renaming ? (
        <RenameField rename={rename} label="Session name" className="rename-input session-rename" />
      ) : (
        <h1 className="session-title" title={title}>{title}</h1>
      )}
      <span className="session-overflow">
        <MenuTrigger title={SESSION_ACTIONS} onClick={menu.show} />
        {menu.open && (
          <MenuSurface title={SESSION_ACTIONS} wide={wide} onClose={menu.close} placement="below-start" className="session-menu">
            {(dismiss) => {
              const pick = (run: () => void) => () => {
                dismiss();
                run();
              };
              return (
                <>
                  <MenuItem label="Rename session" onPick={pick(() => rename.start(session.name))} />
                  <MenuItem label="Review session changes" onPick={pick(() => openSidePanel("changes"))} />
                  <MenuItem label={SPLIT_RIGHT} disabled={!canSplit} onPick={pick(() => onSplit("horizontal"))} />
                  <MenuItem label={SPLIT_DOWN} disabled={!canSplit} onPick={pick(() => onSplit("vertical"))} />
                  <MenuItem label="New session" onPick={pick(links.onNewSession)} />
                  <MenuSeparator />
                  {runtime === LOCAL && group && <MenuItem label="Project archive" onPick={pick(() => links.onArchive(group.id))} />}
                  <MenuItem label="Variants" onPick={pick(links.onVariants)} />
                  <MenuSeparator />
                  <MenuItem
                    label="Close session"
                    danger
                    onPick={pick(() => {
                      void closeSession(store, item).then((closed) => {
                        if (closed) onBack();
                      });
                    })}
                  />
                </>
              );
            }}
          </MenuSurface>
        )}
      </span>
      <span className="session-room" />
      {dot && <span className={`notice-dot ${dot.tone}`} role="img" aria-label={dot.label} />}
      <button
        className={filesShown ? "round files-toggle on" : "round files-toggle"}
        type="button"
        title={wide ? `${FILES_LABEL} (${filesHint})` : FILES_LABEL}
        aria-label={FILES_LABEL}
        aria-pressed={filesShown}
        onClick={onFiles}
      >
        <Glyph name="panel" />
      </button>
    </header>
  );
}
