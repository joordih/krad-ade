import type { AcpConfigOption } from "../../../protocol/AcpConfigOption";
import type { AcpConfigOptionId } from "../../../protocol/AcpConfigOptionId";
import type { AcpConfigValue } from "../../../protocol/AcpConfigValue";
import type { AcpModeId } from "../../../protocol/AcpModeId";
import type { AcpModes } from "../../../protocol/AcpModes";
import { Icon } from "../../primitives/Icon";
import { MenuItem, MenuSection, MenuSurface, useMenu } from "../../primitives/Menu";
import { ControlPill } from "./ControlPill";
import { acpModeLabel, acpOptionLabel } from "./acp";

const MODE_TITLE = "The agent's mode";
const MODE_HEADER = "Mode";
const OPTION_TITLE = "The agent's setting";

export function AcpModeControl({ modes, wide, onMode }: { modes: AcpModes; wide: boolean; onMode: (mode: AcpModeId) => void }) {
  const menu = useMenu();
  return (
    <div className="control">
      <ControlPill title={MODE_TITLE} open={menu.open} onClick={menu.show}>
        <Icon name="square-lock-02" size="xs" tone="muted" />
        <span className="control-label">{acpModeLabel(modes)}</span>
        <Icon name="arrow-down-01" size="xs" tone="subtle" />
      </ControlPill>
      {menu.open && (
        <MenuSurface title={MODE_TITLE} wide={wide} onClose={menu.close} placement="above-start">
          {(dismiss) => (
            <>
              {wide && <MenuSection>{MODE_HEADER}</MenuSection>}
              {modes.available.map((mode) => (
                <MenuItem
                  key={mode.id}
                  label={mode.name}
                  detail={mode.description ?? undefined}
                  checked={mode.id === modes.current}
                  onPick={() => {
                    onMode(mode.id);
                    dismiss();
                  }}
                />
              ))}
            </>
          )}
        </MenuSurface>
      )}
    </div>
  );
}

export function AcpOptionControl({
  option,
  wide,
  onChoose,
}: {
  option: AcpConfigOption;
  wide: boolean;
  onChoose: (option: AcpConfigOptionId, value: AcpConfigValue) => void;
}) {
  const menu = useMenu();
  return (
    <div className="control">
      <ControlPill title={OPTION_TITLE} open={menu.open} onClick={menu.show}>
        <Icon name="flash" size="xs" tone="muted" />
        <span className="control-label">{acpOptionLabel(option)}</span>
        <Icon name="arrow-down-01" size="xs" tone="subtle" />
      </ControlPill>
      {menu.open && (
        <MenuSurface title={option.name} wide={wide} onClose={menu.close} placement="above-end">
          {(dismiss) => (
            <>
              {wide && <MenuSection>{option.name}</MenuSection>}
              {option.choices.map((choice) => (
                <MenuItem
                  key={choice.value}
                  label={choice.name}
                  detail={choice.description ?? undefined}
                  checked={choice.value === option.current}
                  onPick={() => {
                    onChoose(option.id, choice.value);
                    dismiss();
                  }}
                />
              ))}
            </>
          )}
        </MenuSurface>
      )}
    </div>
  );
}
