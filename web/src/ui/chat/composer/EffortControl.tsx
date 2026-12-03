import { useEffect, useState, type CSSProperties } from "react";
import type { Effort } from "../../../protocol/Effort";
import { Icon } from "../../primitives/Icon";
import { MenuItem, MenuSection, MenuSurface, useMenu } from "../../primitives/Menu";
import { ControlPill } from "./ControlPill";
import { effortLabel, effortMeaning, effortTrigger, levelShare, meterStep } from "./controls";
import { effortAt, effortIndex, effortShare } from "./effortSlider";
import type { ModelFacts } from "./models";

const EFFORT_TITLE = "Reasoning effort";
const NO_EFFORT = "This model has no reasoning effort levels to choose from";
const ONE_EFFORT = "This model thinks at a single effort level";
const LIGHTER = "Lighter, quicker";
const DEEPER = "Deeper, slower";
const HELP = "What each level means for this model";
const HELP_TITLE = "What each level means";
const DEFAULT_LABEL = "Default";

function Meter({ at, steps }: { at: number | undefined; steps: number }) {
  return (
    <span className="effort-meter" aria-hidden="true">
      {Array.from({ length: steps }, (_, step) => (
        <span
          key={step}
          className={at !== undefined && step <= at ? "effort-bar on" : "effort-bar"}
          style={{ "--krad-web-share": levelShare(step, steps) } as CSSProperties}
        />
      ))}
    </span>
  );
}

function Slider({
  efforts,
  effort,
  defaultEffort,
  onEffort,
}: {
  efforts: readonly Effort[];
  effort: Effort | null;
  defaultEffort: Effort | null;
  onEffort: (effort: Effort) => void;
}) {
  const steps = efforts.length;
  const signature = efforts.join("|");
  const [position, setPosition] = useState(() => effortIndex(efforts, effort, defaultEffort));
  const [help, setHelp] = useState(false);
  const [touched, setTouched] = useState(false);

  useEffect(() => {
    setPosition(effortIndex(efforts, effort, defaultEffort));
    setTouched(false);
  }, [signature, effort, defaultEffort]);

  function move(next: number) {
    setPosition(next);
    setTouched(true);
  }

  function commit() {
    const chosen = effortAt(efforts, position);
    if (!chosen || chosen === effort) return;
    onEffort(chosen);
  }

  const label = effort === null && !touched ? DEFAULT_LABEL : effortLabel(efforts[position]);

  return (
    <div className="effort-slider">
      <div className="effort-slider-head">
        <span className="effort-level">{label}</span>
        <button
          className={help ? "effort-help-toggle on" : "effort-help-toggle"}
          title={HELP}
          aria-label={HELP}
          aria-pressed={help}
          onClick={() => setHelp(!help)}
        >
          ?
        </button>
      </div>
      <div className="effort-track" style={{ "--krad-web-effort-share": effortShare(position, steps) } as CSSProperties}>
        <input
          className="effort-range"
          type="range"
          min={0}
          max={Math.max(steps - 1, 0)}
          step={1}
          value={position}
          aria-label={EFFORT_TITLE}
          onChange={(event) => move(Number(event.target.value))}
          onPointerUp={commit}
          onKeyUp={commit}
        />
      </div>
      <div className="effort-ends">
        <span>{LIGHTER}</span>
        <span>{DEEPER}</span>
      </div>
      {help && (
        <div className="effort-help">
          <div className="effort-help-title">{HELP_TITLE}</div>
          <ul className="effort-help-list">
            {efforts.map((level) => (
              <li key={level} className={level === efforts[position] ? "effort-help-row on" : "effort-help-row"}>
                <span className="effort-help-level">{effortLabel(level)}</span>
                <span className="effort-help-meaning">{effortMeaning(level)}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

export function EffortControl({ facts, wide, onEffort }: { facts: ModelFacts; wide: boolean; onEffort: (effort: Effort) => void }) {
  const menu = useMenu();
  const steps = facts.efforts.length;
  const trigger = effortTrigger(facts.offersEffort, steps);
  if (trigger === "hidden") return null;
  const label = effortLabel(facts.effort);
  if (trigger === "disabled") {
    return (
      <ControlPill title={steps === 0 ? NO_EFFORT : ONE_EFFORT} disabled>
        <Icon name="flash" size="xs" tone="disabled" />
        <span>{label}</span>
      </ControlPill>
    );
  }
  return (
    <div className="control">
      <ControlPill title={EFFORT_TITLE} open={menu.open} onClick={menu.show}>
        <Icon name="flash" size="xs" tone="muted" />
        <span className="control-label">{label}</span>
        <Meter at={meterStep(facts.efforts, facts.effort, facts.defaultEffort)} steps={steps} />
        <Icon name="arrow-down-01" size="xs" tone="subtle" />
      </ControlPill>
      {menu.open && (
        <MenuSurface title={EFFORT_TITLE} wide={wide} onClose={menu.close} placement="above-end" className={wide ? "effort-popover" : undefined}>
          {() =>
            wide ? (
              <Slider efforts={facts.efforts} effort={facts.effort} defaultEffort={facts.defaultEffort} onEffort={onEffort} />
            ) : (
              <>
                <MenuSection>{EFFORT_TITLE}</MenuSection>
                {facts.efforts.map((effort: Effort) => (
                  <MenuItem
                    key={effort}
                    label={effortLabel(effort)}
                    detail={effortMeaning(effort)}
                    checked={(facts.effort ?? facts.defaultEffort) === effort}
                    onPick={() => {
                      onEffort(effort);
                      menu.close();
                    }}
                  />
                ))}
              </>
            )
          }
        </MenuSurface>
      )}
    </div>
  );
}
