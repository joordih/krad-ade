import type { AttentionTarget } from "../../protocol/AttentionTarget";
import type { SidebarDensity } from "../../protocol/SidebarDensity";
import { forgetPairing } from "../../runtime/http";
import { confirmDialog } from "../../state/dialogs";
import { delegations, useDelegations } from "../../state/delegations";
import { LOCAL, type AppState, type AppStore, type RuntimeKey } from "../../state/store";
import { DELEGATION_TOGGLE_LABEL } from "../../state/workers";
import { Icon } from "../primitives/Icon";
import { MenuItem, MenuSeparator, MenuSurface, MenuTrigger, useMenu } from "../primitives/Menu";
import { warn } from "../primitives/send";
import { AttentionInbox } from "./AttentionInbox";
import { NotificationsButton } from "./NotificationsButton";

const FORGET_QUESTION = "Forget this browser?";
const FORGET_DETAIL = "You will need a new pairing code to use it again.";
const FORGET_LABEL = "Forget";
const BROWSER_MENU = "This browser";
const SIDEBAR_MENU = "Sidebar";
const SIDEBAR_MENU_TITLE = "Choose what the sidebar shows";
const COMPACT_LABEL = "Compact view";
const ATTENTION_TITLE = "Attention";
const JUMP_TITLE = "Jump to what needs attention";
const ANSWER_DENIED = "This browser cannot answer";
const WAITING_LABEL = "waiting";

async function forget(): Promise<void> {
  const confirmed = await confirmDialog({
    title: FORGET_QUESTION,
    detail: FORGET_DETAIL,
    confirmLabel: FORGET_LABEL,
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

export function SidebarHead({
  store,
  state,
  environment,
  environments,
  onEnvironment,
  attentionCount,
  onJump,
  onOpenTarget,
  density,
  onToggleDensity,
  wide,
}: {
  store: AppStore;
  state: AppState;
  environment: string;
  environments: readonly string[];
  onEnvironment: (name: string) => void;
  attentionCount: number;
  onJump: () => void;
  onOpenTarget: (runtime: RuntimeKey, target: AttentionTarget) => void;
  density: SidebarDensity;
  onToggleDensity: () => void;
  wide: boolean;
}) {
  const browser = useMenu();
  const options = useMenu();
  const inbox = useMenu();
  const delegation = useDelegations();
  const canAnswer = store.client(LOCAL)?.permissions?.includes("answer") ?? false;
  const pending = delegation.pending.length;
  return (
    <div className="sidebar-head">
      <label className="env-switch">
        <Icon name="layers-01" size="sm" />
        <select value={environment} onChange={(event) => onEnvironment(event.target.value)}>
          {environments.map((name) => (
            <option key={name} value={name}>
              {name}
            </option>
          ))}
        </select>
        <Icon name="arrow-down-01" size="sm" />
      </label>
      <div className="sidebar-tools">
        <button
          className={inbox.open ? "round attention-toggle open" : "round attention-toggle"}
          title={ATTENTION_TITLE}
          aria-label={ATTENTION_TITLE}
          aria-expanded={inbox.open}
          onClick={inbox.show}
        >
          <Icon name="notification-01" size="sm" tone={attentionCount > 0 ? "attention" : undefined} />
          {attentionCount > 0 && <span className="attention-badge">{attentionCount}</span>}
        </button>
        {attentionCount > 0 && (
          <button
            className="round jump"
            title={JUMP_TITLE}
            aria-label={JUMP_TITLE}
            onClick={() => {
              inbox.close();
              onJump();
            }}
          >
            <Icon name="target-02" size="sm" />
          </button>
        )}
        <NotificationsButton />
        <div className="head-menu">
          <MenuTrigger title={SIDEBAR_MENU_TITLE} onClick={options.show} className="head-more" icon="list-view" />
          {options.open && (
            <MenuSurface title={SIDEBAR_MENU} wide={wide} onClose={options.close}>
              {(dismiss) => (
                <MenuItem
                  icon="collapse-all"
                  label={COMPACT_LABEL}
                  checked={density === "compact"}
                  onPick={() => {
                    onToggleDensity();
                    dismiss();
                  }}
                />
              )}
            </MenuSurface>
          )}
        </div>
        <div className="head-menu">
          <MenuTrigger title={BROWSER_MENU} onClick={browser.show} className="head-more" />
          {browser.open && (
            <MenuSurface title={BROWSER_MENU} wide={wide} onClose={browser.close}>
              {(dismiss) => (
                <>
                  <MenuItem
                    icon="user-group"
                    label={DELEGATION_TOGGLE_LABEL}
                    detail={canAnswer ? (pending > 0 ? `${pending} ${WAITING_LABEL}` : undefined) : ANSWER_DENIED}
                    checked={delegation.enabled}
                    disabled={!canAnswer}
                    onPick={() => {
                      delegations.setEnabled(!delegation.enabled);
                      dismiss();
                    }}
                  />
                  <MenuSeparator />
                  <MenuItem
                    icon="plug-socket"
                    label="Forget this browser"
                    danger
                    onPick={() => {
                      dismiss();
                      void forget();
                    }}
                  />
                </>
              )}
            </MenuSurface>
          )}
        </div>
      </div>
      {inbox.open && (
        <AttentionInbox
          store={store}
          state={state}
          wide={wide}
          onClose={inbox.close}
          onJump={onJump}
          onOpen={onOpenTarget}
        />
      )}
    </div>
  );
}
