import type { CloudSessionAction, LocalSession } from "../../state/cloud";
import { cloudSessionActions, hostedCloudItem } from "../../state/cloud";
import {
  bringCloudHomeCommand,
  openCloudRequestCommand,
  pushCloudBranchCommand,
  sendToCloudCommand,
} from "../../state/commands/cloud";
import type { SessionItem } from "../../state/sessions";
import { LOCAL, type AppStore } from "../../state/store";
import { MenuItem, MenuSeparator } from "../primitives/Menu";
import { sendCommand } from "../primitives/send";

export function CloudSessionActions({
  store,
  item,
  onDone,
}: {
  store: AppStore;
  item: SessionItem;
  onDone: () => void;
}) {
  const canDrive = store.client(LOCAL)?.permissions?.includes("drive") ?? false;
  const placed = hostedCloudItem(store.snapshot().views, item);
  if (!placed) return null;
  const target: LocalSession = placed;
  const actions = cloudSessionActions(store.view(LOCAL), target, canDrive);
  if (actions.length === 0) return null;

  function pick(action: CloudSessionAction) {
    if (action.kind === "send") {
      sendCommand(store, LOCAL, sendToCloudCommand(target.environment, target.session.id, action.runner));
    }
    if (action.kind === "push") sendCommand(store, LOCAL, pushCloudBranchCommand(target.environment, target.session.id));
    if (action.kind === "open_request") sendCommand(store, LOCAL, openCloudRequestCommand(target.environment, target.session.id));
    if (action.kind === "bring_home") sendCommand(store, LOCAL, bringCloudHomeCommand(target.environment, target.session.id));
    onDone();
  }

  return (
    <>
      <MenuSeparator />
      {actions.map((action) => (
        <MenuItem
          key={`${action.kind}-${action.label}-${action.kind === "send" ? action.runner : ""}`}
          icon={iconFor(action)}
          label={action.label}
          detail={detailFor(action)}
          disabled={action.kind === "blocked"}
          onPick={() => pick(action)}
        />
      ))}
    </>
  );
}

function iconFor(action: CloudSessionAction): string {
  switch (action.kind) {
    case "push":
      return "git-branch";
    case "open_request":
      return "git-pull-request";
    case "bring_home":
      return "home-01";
    default:
      return "cloud";
  }
}

function detailFor(action: CloudSessionAction): string | undefined {
  if (action.kind === "blocked" || action.kind === "send") return action.detail;
  return undefined;
}
