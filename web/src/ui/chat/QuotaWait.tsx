import type { SerdeSystemTime } from "../../protocol/SerdeSystemTime";
import { quotaWaitText } from "./quotaWaitTime";

const CANCEL_LABEL = "Cancel";

export function QuotaWait({ resumeAt, onCancel }: { resumeAt: SerdeSystemTime; onCancel: () => void }) {
  return (
    <div className="quota-wait">
      <span className="quota-wait-text">{quotaWaitText(resumeAt, new Date())}</span>
      <button className="button" onClick={onCancel}>
        {CANCEL_LABEL}
      </button>
    </div>
  );
}
