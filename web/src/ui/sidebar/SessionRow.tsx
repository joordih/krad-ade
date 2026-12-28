import type { AttentionKind } from "../../protocol/AttentionKind";
import { renameSessionCommand } from "../../state/commands/sessions";
import type { SessionItem } from "../../state/sessions";
import type { Twig } from "../../state/sessionTree";
import type { AppStore } from "../../state/store";
import { Glyph } from "../primitives/Glyph";
import { Icon } from "../primitives/Icon";
import { useLongPress } from "../primitives/longPress";
import { MenuItem, MenuSeparator, MenuSurface, MenuTrigger, useMenu } from "../primitives/Menu";
import { RenameField, useRename } from "../primitives/RenameField";
import { sendCommand } from "../primitives/send";
import type { HarnessSource } from "../../state/harnesses";
import { closeSession } from "./closeSession";
import { CloudSessionActions } from "./CloudSessionActions";
import { noticeDot, sessionCaption, sessionTooltip, statusLook } from "./sessionDetail";
import { sessionGlyphClass, sessionIcon } from "./sessionLook";
import { SessionLookPopover } from "./SessionLookPopover";
import { TwigLines } from "./TwigLines";

const CLOSE_TOOLTIP = "Close session; its terminals and chats close with it";
const MUTE_TOOLTIP = "Mute notifications and sounds from this session";
const UNMUTE_TOOLTIP = "Notify again about this session";

export function SessionRow({
  store,
  item,
  twig,
  selected,
  notice,
  settings,
  wide,
  onSelect,
  onClosed,
}: {
  store: AppStore;
  item: SessionItem;
  twig: Twig;
  selected: boolean;
  notice: AttentionKind | undefined;
  settings: HarnessSource | undefined;
  wide: boolean;
  onSelect: () => void;
  onClosed: () => void;
}) {
  const menu = useMenu();
  const lookMenu = useMenu();
  const longPress = useLongPress(menu.show);
  const { session, environment, runtime } = item;
  const muted = session.attention === "muted";
  const rename = useRename((draft) => {
    if (draft.trim() !== session.name) sendCommand(store, runtime, renameSessionCommand(environment, session.id, draft));
  });

  async function close() {
    if (await closeSession(store, item)) onClosed();
  }

  const dot = noticeDot(notice);
  const activity = !wide && !dot && item.state === "Working" ? statusLook(item.state) : undefined;
  const caption = sessionCaption(item.nodes, settings);
  const toggleMute = () =>
    sendCommand(store, runtime, {
      area: "session",
      environment,
      edit: { verb: "toggle_attention", session: session.id },
    });
  const rowClass = selected ? "session-row selected" : "session-row";
  const glyph = (session.look?.icon || session.look?.color) && (
    <span className={sessionGlyphClass(session.look)}>
      <Icon name={sessionIcon(session.look.icon)} size="sm" />
    </span>
  );

  return (
    <div className={twig.worker ? "session-row-wrap worker" : "session-row-wrap"}>
      <TwigLines twig={twig} />
      {rename.renaming ? (
        <div className={`${rowClass} renaming`}>
          {glyph}
          <RenameField rename={rename} label="Session name" className="rename-input" />
        </div>
      ) : (
        <div
          role="button"
          tabIndex={0}
          className={rowClass}
          title={wide ? sessionTooltip(session.name, caption, item.state, dot) : undefined}
          aria-current={selected ? "true" : undefined}
          onClick={() => {
            if (!longPress.consume()) onSelect();
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") onSelect();
          }}
          onContextMenu={(event) => {
            event.preventDefault();
            menu.show();
          }}
          {...longPress.handlers}
        >
          {glyph}
          <span className="texts">
            <span className="name">{session.name}</span>
            {!wide && <span className="detail">{caption}</span>}
          </span>
          {item.cloud && <Icon name="cloud" size="sm" tone="muted" />}
          {wide && (
            <span className="hover-tools">
              <button
                className="row-tool"
                title={muted ? UNMUTE_TOOLTIP : MUTE_TOOLTIP}
                aria-label={muted ? UNMUTE_TOOLTIP : MUTE_TOOLTIP}
                onClick={(event) => {
                  event.stopPropagation();
                  toggleMute();
                }}
              >
                <Icon name={muted ? "notification-01" : "notification-off-01"} size="sm" />
              </button>
              {selected && (
                <button
                  className="row-tool"
                  title={CLOSE_TOOLTIP}
                  aria-label={CLOSE_TOOLTIP}
                  onClick={(event) => {
                    event.stopPropagation();
                    close();
                  }}
                >
                  <Glyph name="close" />
                </button>
              )}
            </span>
          )}
          {muted && <Icon name="notification-off-01" size="sm" tone="muted" />}
          {activity && (
            <span role="img" aria-label="Working">
              <Icon name={activity.icon} size="sm" tone={activity.tone} spins={activity.spins} />
            </span>
          )}
          {dot && <span className={`notice-dot ${dot.tone}`} role="img" aria-label={dot.label} />}
        </div>
      )}
      {!wide && <MenuTrigger title={`${session.name} actions`} onClick={menu.show} />}
      {menu.open && (
        <MenuSurface title={session.name} wide={wide} onClose={menu.close} className="fill">
          {(dismiss) => (
            <>
              <MenuItem
                icon="pencil-edit-01"
                label="Rename"
                onPick={() => {
                  rename.start(session.name);
                  dismiss();
                }}
              />
              <MenuItem
                icon="ai-magic"
                label="Appearance"
                onPick={() => {
                  dismiss();
                  lookMenu.show();
                }}
              />
              <MenuItem
                icon={muted ? "notification-01" : "notification-off-01"}
                label={muted ? "Notify again about this session" : "Mute this session"}
                onPick={() => {
                  toggleMute();
                  dismiss();
                }}
              />
              <CloudSessionActions store={store} item={item} onDone={dismiss} />
              <MenuSeparator />
              <MenuItem
                icon="cancel-01"
                label="Close session"
                danger
                onPick={() => {
                  dismiss();
                  close();
                }}
              />
            </>
          )}
        </MenuSurface>
      )}
      {lookMenu.open && (
        <SessionLookPopover
          store={store}
          item={item}
          wide={wide}
          onClose={lookMenu.close}
          onCloseSession={close}
        />
      )}
    </div>
  );
}
