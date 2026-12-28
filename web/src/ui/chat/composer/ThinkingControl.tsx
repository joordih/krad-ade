import { Icon } from "../../primitives/Icon";
import { ControlPill } from "./ControlPill";

const LABEL = "Thinking";
const TOOLTIP = "Extended thinking";

export function ThinkingControl({ thinking, onToggle }: { thinking: boolean; onToggle: () => void }) {
  return (
    <ControlPill title={TOOLTIP} on={thinking} tight onClick={onToggle}>
      <Icon name="ai-magic" size="xs" tone={thinking ? "accent" : "muted"} />
      <span className="control-label">{LABEL}</span>
    </ControlPill>
  );
}
