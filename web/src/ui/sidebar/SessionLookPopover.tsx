import type { Hue } from "../../protocol/Hue";
import type { SessionIcon } from "../../protocol/SessionIcon";
import type { SessionLook } from "../../protocol/SessionLook";
import type { SessionItem } from "../../state/sessions";
import { renameSessionCommand, setSessionLookCommand } from "../../state/commands/sessions";
import type { AppStore } from "../../state/store";
import { Icon } from "../primitives/Icon";
import { Floating } from "../primitives/Menu";
import { sendCommand } from "../primitives/send";
import { HUES, SESSION_ICONS, sessionGlyphClass, sessionIcon, sessionHueClass } from "./sessionLook";

const TITLE = "Appearance";
const NAME_PLACEHOLDER = "Session name";
const ICON_LABEL = "Session icon";
const COLOR_LABEL = "Session colour";
const NO_ICON_LABEL = "No icon";
const NO_COLOR_LABEL = "No colour";
const CLOSE_LABEL = "Close session";

export function SessionLookPopover({
  store,
  item,
  wide,
  onClose,
  onCloseSession,
}: {
  store: AppStore;
  item: SessionItem;
  wide: boolean;
  onClose: () => void;
  onCloseSession: () => void;
}) {
  const { session, environment, runtime } = item;
  const look = session.look ?? {};
  const glyphClass = sessionGlyphClass(look);

  function pick(next: SessionLook) {
    sendCommand(store, runtime, setSessionLookCommand(environment, session.id, next));
  }

  function pickIcon(icon: SessionIcon | null) {
    pick({ ...look, icon });
  }

  function pickColor(color: Hue | null) {
    pick({ ...look, color });
  }

  return (
    <Floating title={TITLE} wide={wide} onClose={onClose} className="look-popover">
      <div className="look-form">
        <input
          className="look-name"
          aria-label={NAME_PLACEHOLDER}
          placeholder={NAME_PLACEHOLDER}
          defaultValue={session.name}
          onChange={(event) => {
            sendCommand(store, runtime, renameSessionCommand(environment, session.id, event.target.value));
          }}
        />
        <div className={glyphClass}>
          <span className="look-label">{ICON_LABEL}</span>
          <div className="look-grid">
            <button
              className={look.icon == null ? "look-cell selected" : "look-cell"}
              title={NO_ICON_LABEL}
              aria-label={NO_ICON_LABEL}
              aria-pressed={look.icon == null}
              onClick={() => pickIcon(null)}
            >
              <Icon name="layers-01" size="sm" />
            </button>
            {SESSION_ICONS.map((icon) => (
              <button
                key={icon}
                className={look.icon === icon ? "look-cell selected" : "look-cell"}
                title={icon}
                aria-label={icon}
                aria-pressed={look.icon === icon}
                onClick={() => pickIcon(icon)}
              >
                <Icon name={sessionIcon(icon)} size="sm" />
              </button>
            ))}
          </div>
        </div>
        <div className="look-colors">
          <span className="look-label">{COLOR_LABEL}</span>
          <div className="look-swatches">
            <button
              className={look.color == null ? "look-swatch none selected" : "look-swatch none"}
              title={NO_COLOR_LABEL}
              aria-label={NO_COLOR_LABEL}
              aria-pressed={look.color == null}
              onClick={() => pickColor(null)}
            >
              <Icon name="cancel-01" size="xs" />
            </button>
            {HUES.map((hue) => (
              <button
                key={hue}
                className={[
                  "look-swatch",
                  sessionHueClass(hue),
                  look.color === hue ? "selected" : "",
                ]
                  .filter(Boolean)
                  .join(" ")}
                title={hue}
                aria-label={hue}
                aria-pressed={look.color === hue}
                onClick={() => pickColor(hue)}
              />
            ))}
          </div>
        </div>
        <div className="look-rule" />
        <button
          className="look-close-session"
          onClick={() => {
            onClose();
            onCloseSession();
          }}
        >
          <Icon name="cancel-01" size="sm" tone="error" />
          {CLOSE_LABEL}
        </button>
      </div>
    </Floating>
  );
}
