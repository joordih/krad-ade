import type { HealthRow } from "../../state/health";
import { harnessIcon, harnessLabel, harnessTone } from "../../state/harnesses";
import { pushToast } from "../../state/toasts";
import { Icon } from "../primitives/Icon";

const COPY_TITLE = "Copy the fix";
const COPIED = "Copied";
const COPY_FAILED = "Couldn't copy the fix.";

function copyFix(fix: string) {
  navigator.clipboard.writeText(fix).then(
    () => pushToast({ level: "success", text: COPIED }),
    () => pushToast({ level: "error", text: COPY_FAILED }),
  );
}

export function HealthRows({ rows }: { rows: HealthRow[] }) {
  return (
    <div className="health-rows">
      {rows.map((row) => (
        <div className="health-row" key={row.harness}>
          <Icon name={harnessIcon(row.harness)} size="md" tone={harnessTone(row.harness)} />
          <div className="health-copy">
            <span className="health-name">{harnessLabel(undefined, row.harness)}</span>
            <span className="health-detail">{row.line.detail}</span>
          </div>
          {row.line.fix && (
            <button
              className="health-fix"
              type="button"
              title={COPY_TITLE}
              aria-label={`${COPY_TITLE}: ${row.line.fix}`}
              onClick={() => copyFix(row.line.fix ?? "")}
            >
              <Icon name="copy-01" size="sm" tone="muted" />
            </button>
          )}
        </div>
      ))}
    </div>
  );
}
