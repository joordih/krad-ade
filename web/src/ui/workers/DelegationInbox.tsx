import type { Request } from "../../protocol/Request";
import { delegations, useDelegations } from "../../state/delegations";

function requestKind(request: Request): string {
  if (typeof request === "string") return request;
  return Object.keys(request)[0] ?? "Request";
}

export function DelegationInbox() {
  const { enabled, pending } = useDelegations();
  if (!enabled || pending.length === 0) return null;
  return (
    <aside className="worker-inbox">
      <header className="worker-inbox-head">Agent requests</header>
      <div className="worker-inbox-list">
        {pending.map((entry) => (
          <div className="worker-inbox-row" key={`${entry.runtime}/${entry.request.delegation}`}>
            <span className="worker-inbox-kind">{requestKind(entry.request.request)}</span>
            <span className="worker-inbox-runtime">{entry.runtime}</span>
            <button className="button worker-choice reject" onClick={() => delegations.refuse(entry)}>
              Refuse
            </button>
          </div>
        ))}
      </div>
    </aside>
  );
}
