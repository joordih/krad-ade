import { useRef } from "react";
import type { SidebarDensity } from "../../protocol/SidebarDensity";
import { forgetPairing } from "../../runtime/http";
import { delegations, useDelegations } from "../../state/delegations";
import { confirmDialog } from "../../state/dialogs";
import { LOCAL, type AppStore } from "../../state/store";
import { DELEGATION_TOGGLE_LABEL } from "../../state/workers";
import { Glyph } from "../primitives/Glyph";
import { MenuItem, MenuSeparator, MenuSurface, useMenu } from "../primitives/Menu";
import { warn } from "../primitives/send";
import { useNotifications } from "./useNotifications";

const TITLE = "This browser";
const NOTIFY_LABEL = "Agent notifications";
const COMPACT_LABEL = "Compact view";
const CHOOSE_BACKDROP = "Choose backdrop image…";
const CLEAR_BACKDROP = "Clear backdrop image";
const FORGET_QUESTION = "Forget this browser?";
const FORGET_DETAIL = "You will need a new pairing code to use it again.";
const FORGET_CONFIRM = "Forget";
const FORGET_LABEL = "Forget this browser";
const ANSWER_DENIED = "This browser cannot answer";
const WAITING_LABEL = "waiting";

export type BackdropChoice = {
  image: string | undefined;
  choose: (file: File) => void;
  clear: () => void;
};

async function forget(): Promise<void> {
  const confirmed = await confirmDialog({
    title: FORGET_QUESTION,
    detail: FORGET_DETAIL,
    confirmLabel: FORGET_CONFIRM,
    tone: "destructive",
  });
  if (!confirmed) return;
  try {
    await forgetPairing();
    location.reload();
  } catch (error) {
    warn(error);
  }
}

export function BrowserMenu({
  store,
  density,
  onToggleDensity,
  backdrop,
  wide,
}: {
  store: AppStore;
  density: SidebarDensity;
  onToggleDensity: () => void;
  backdrop: BackdropChoice;
  wide: boolean;
}) {
  const menu = useMenu();
  const notifications = useNotifications();
  const delegation = useDelegations();
  const file = useRef<HTMLInputElement>(null);
  const canAnswer = store.client(LOCAL)?.permissions?.includes("answer") ?? false;
  const pending = delegation.pending.length;
  const delegationDetail = pending > 0 ? `${pending} ${WAITING_LABEL}` : undefined;

  return (
    <div className="sidebar-foot">
      <button className="sidebar-action" type="button" aria-haspopup="menu" aria-expanded={menu.open} onClick={menu.show}>
        <Glyph name="local" />
        <span className="sidebar-action-label">{TITLE}</span>
        {pending > 0 && <span className="notice-dot waiting" />}
      </button>
      <input
        ref={file}
        className="hidden-input"
        type="file"
        accept="image/*"
        aria-label={CHOOSE_BACKDROP}
        onChange={(event) => {
          const chosen = event.target.files?.[0];
          event.target.value = "";
          if (chosen) backdrop.choose(chosen);
        }}
      />
      {menu.open && (
        <MenuSurface title={TITLE} wide={wide} onClose={menu.close} placement="above-start">
          {(dismiss) => {
            const pick = (run: () => void) => () => {
              dismiss();
              run();
            };
            return (
              <>
                <MenuItem
                  icon="notification-01"
                  label={NOTIFY_LABEL}
                  detail={notifications.detail}
                  checked={notifications.on}
                  toggle
                  disabled={!notifications.available}
                  onPick={pick(() => void notifications.toggle())}
                />
                <MenuItem
                  icon="user-group"
                  label={DELEGATION_TOGGLE_LABEL}
                  detail={canAnswer ? delegationDetail : ANSWER_DENIED}
                  checked={delegation.enabled}
                  toggle
                  disabled={!canAnswer}
                  onPick={pick(() => delegations.setEnabled(!delegation.enabled))}
                />
                <MenuSeparator />
                <MenuItem
                  icon="collapse-all"
                  label={COMPACT_LABEL}
                  checked={density === "compact"}
                  toggle
                  onPick={pick(onToggleDensity)}
                />
                <MenuItem icon="attachment-01" label={CHOOSE_BACKDROP} onPick={pick(() => file.current?.click())} />
                <MenuItem icon="cancel-01" label={CLEAR_BACKDROP} disabled={!backdrop.image} onPick={pick(backdrop.clear)} />
                <MenuSeparator />
                <MenuItem icon="plug-socket" label={FORGET_LABEL} danger onPick={pick(() => void forget())} />
              </>
            );
          }}
        </MenuSurface>
      )}
    </div>
  );
}
