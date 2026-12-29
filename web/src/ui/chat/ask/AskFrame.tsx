import type { ReactNode } from "react";

export function AskFrame({ title, pending, children, onStop }: { onStop?: () => void; title: string; pending: number; children: ReactNode }) {
  return (
    <div className="ask-card chat-ask" role="group" aria-label={title}>
      <div className="ask-head">
        <span className="waiting-dot" aria-hidden="true" />
        <span className="ask-title" title={title}>
          {title}
        </span>
        {pending > 1 && <span className="ask-pending">{`${pending} pending`}</span>}
        {onStop && <button className="button quiet" onClick={onStop}>Stop</button>}
      </div>
      {children}
    </div>
  );
}
