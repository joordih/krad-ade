import type { TerminalGroup } from "../../protocol/TerminalGroup";
import { NEW_CLOUD_SESSION, groupCloud } from "../../state/cloud";
import { createCloudSessionCommand } from "../../state/commands/cloud";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { Icon } from "../primitives/Icon";
import { MenuItem, MenuSurface, useMenu } from "../primitives/Menu";
import { sendCommand } from "../primitives/send";

export function CloudGroupButton({
  store,
  state,
  environment,
  group,
  wide,
}: {
  store: AppStore;
  state: AppState;
  environment: string;
  group: TerminalGroup;
  wide: boolean;
}) {
  const menu = useMenu();
  const canDrive = store.client(LOCAL)?.permissions?.includes("drive") ?? false;
  if (!canDrive) return null;
  const cloud = groupCloud(state.views[LOCAL], environment, group);
  const blocked = cloud.blocked !== undefined;
  const only = cloud.choices.length === 1 ? cloud.choices[0] : undefined;

  function create(runner: number) {
    sendCommand(store, LOCAL, createCloudSessionCommand(environment, group.id, runner));
  }

  return (
    <span className="group-cloud">
      <button
        className="row-tool group-cloud-button"
        type="button"
        title={cloud.blocked ?? NEW_CLOUD_SESSION}
        aria-label={cloud.blocked ?? NEW_CLOUD_SESSION}
        aria-haspopup={only ? undefined : "menu"}
        disabled={blocked}
        onClick={() => {
          if (only) create(only.runner);
          else menu.show();
        }}
      >
        <Icon name="cloud" size="sm" />
      </button>
      {menu.open && (
        <MenuSurface title={NEW_CLOUD_SESSION} wide={wide} onClose={menu.close}>
          {(dismiss) =>
            cloud.choices.map((choice) => (
              <MenuItem
                key={choice.runner}
                icon="cloud"
                label={choice.label}
                detail={choice.detail}
                onPick={() => {
                  create(choice.runner);
                  dismiss();
                }}
              />
            ))
          }
        </MenuSurface>
      )}
    </span>
  );
}
