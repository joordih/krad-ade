import type { HealthPlace } from "../../protocol/HealthPlace";
import { healthRows, placeHint, type Health } from "../../state/health";
import { Icon } from "../primitives/Icon";
import { HealthRows } from "./HealthRows";

const TITLE = "Agent CLIs";
const CHECK_AGAIN = "Check again";
const CHECKING = "Checking";
const CHECKING_TITLE = "Checking the harnesses";

type Props = {
  health: Health;
  place: HealthPlace;
  checking: boolean;
  onCheck: () => void;
};

export function HarnessHealthView({ health, place, checking, onCheck }: Props) {
  return (
    <main className="main health-main">
      <div className="health-frame">
        <header className="health-head">
          <div className="health-heading">
            <h2>{TITLE}</h2>
            <p>{placeHint(place)}</p>
          </div>
          <button
            className="button health-check"
            type="button"
            onClick={onCheck}
            disabled={checking}
            title={checking ? CHECKING_TITLE : CHECK_AGAIN}
          >
            <Icon name="refresh" size="sm" tone="muted" spins={checking} />
            <span>{checking ? CHECKING : CHECK_AGAIN}</span>
          </button>
        </header>
        <HealthRows rows={healthRows(health, place)} />
      </div>
    </main>
  );
}
