import { THIS_COMPUTER, healthRows, type Health } from "../../state/health";
import { Icon } from "../primitives/Icon";
import { HealthRows } from "./HealthRows";

const TITLE = "Set up a coding agent";
const SUBTITLE = "None of the agents the app runs is ready on this computer yet.";
const INTRO =
  "Krad ADE runs Claude Code, Codex, opencode, Antigravity and Command Code in chats and terminals. Fix one of them below, then check again. The same checks stay in Settings, under Harnesses.";
const CHECK_AGAIN = "Check again";
const NOT_NOW = "Not now";
const CLOSE = "Close";

type Props = {
  health: Health;
  onCheck: () => void;
  onDismiss: () => void;
};

export function HarnessOnboardingSheet({ health, onCheck, onDismiss }: Props) {
  return (
    <div className="dialog-layer health-onboarding">
      <button className="dialog-sheet-scrim" type="button" aria-label={CLOSE} onClick={onDismiss} />
      <section className="dialog-sheet health-onboarding-sheet" role="dialog" aria-modal="true" aria-labelledby="health-onboarding-title">
        <div className="dialog-sheet-head">
          <h2 className="dialog-sheet-title" id="health-onboarding-title">
            {TITLE}
          </h2>
          <button className="round dialog-sheet-close health-close" type="button" aria-label={CLOSE} onClick={onDismiss}>
            <Icon name="cancel-01" size="sm" tone="muted" />
          </button>
        </div>
        <div className="dialog-sheet-body">
          <p className="health-onboarding-subtitle">{SUBTITLE}</p>
          <p className="dialog-sheet-detail">{INTRO}</p>
          <HealthRows rows={healthRows(health, THIS_COMPUTER)} />
          <div className="health-onboarding-actions">
            <button className="button" type="button" onClick={onDismiss}>
              {NOT_NOW}
            </button>
            <button className="button primary" type="button" onClick={onCheck}>
              {CHECK_AGAIN}
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
