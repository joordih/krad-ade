import { Icon } from "../primitives/Icon";

export type SubagentsControl = { shown: boolean; active: number; onToggle: () => void };

const LABEL = "Subagents";
const SHOW = "Show the subagents of this chat";
const HIDE = "Hide the subagents of this chat";

export function SubagentsToggle({ shown, active, onToggle }: SubagentsControl) {
  const title = shown ? HIDE : SHOW;
  return (
    <div className="control">
      <button
        type="button"
        className={shown ? "control-pill on" : "control-pill"}
        aria-pressed={shown}
        aria-label={active > 0 ? `${title}, ${active} active` : title}
        title={title}
        onClick={onToggle}
      >
        <Icon name="workflow-square-10" size="xs" tone={shown ? "accent" : "muted"} />
        <span className="control-label">{LABEL}</span>
        {active > 0 && <span className="subagents-count">{active}</span>}
      </button>
    </div>
  );
}
