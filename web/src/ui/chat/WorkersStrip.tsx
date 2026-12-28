import { harnessIcon, harnessTone } from "../../state/harnesses";
import type { WorkerItem } from "../../state/workers";
import { Icon } from "../primitives/Icon";
import { activeWorkers, workerStatus, workerWaits } from "./activeWorkers";

export function WorkersStrip({ items, onOpen }: { items: readonly WorkerItem[]; onOpen: (item: WorkerItem) => void }) {
  const active = activeWorkers(items);
  if (active.length === 0) return null;
  return (
    <div className="dock-strip workers-strip">
      {active.map((item) => (
        <button key={item.terminal} className="workers-strip-row" title={`Open ${item.task}`} onClick={() => onOpen(item)}>
          <span className={workerWaits(item) ? "waiting-dot" : "working-ring"} aria-hidden="true" />
          <span className="workers-strip-name">{item.task}</span>
          <span className="workers-strip-status">{workerStatus(item)}</span>
          {item.node?.harness && <Icon name={harnessIcon(item.node.harness)} tone={harnessTone(item.node.harness)} />}
        </button>
      ))}
    </div>
  );
}
