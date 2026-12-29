import { useState } from "react";
import type { PermissionMode } from "../../../protocol/PermissionMode";
import { AnswerText } from "../transcript/AnswerText";
import { FEEDBACK_PLACEHOLDER } from "./askWording";
import { NoteField } from "./NoteField";
import type { AskProps } from "./types";

const APPROVALS: { mode: PermissionMode; label: string; primary: boolean }[] = [
  { mode: "acceptEdits", label: "Yes, and accept edits", primary: true },
  { mode: "manual", label: "Yes, approve edits by hand", primary: false },
];

export function PlanAsk({ chat, ask, send, wide, plan }: AskProps & { plan: string }) {
  const [planning, setPlanning] = useState(false);
  return (
    <>
      <div className="ask-plan">
        <AnswerText text={plan} live={false} />
      </div>
      <div className="choices">
        {APPROVALS.map((approval) => (
          <button
            key={approval.mode}
            className={approval.primary ? "button primary" : "button"}
            onClick={() => send({ area: "chat", verb: "approve_plan", chat, ask, mode: approval.mode })}
          >
            {approval.label}
          </button>
        ))}
        <button className="button quiet" aria-expanded={planning} onClick={() => setPlanning(!planning)}>
          No, keep planning…
        </button>
      </div>
      {planning && (
        <NoteField
          placeholder={FEEDBACK_PLACEHOLDER}
          wide={wide}
          onCancel={() => setPlanning(false)}
          onSend={(message) => {
            setPlanning(false);
            send({ area: "chat", verb: "answer_ask", chat, ask, answer: { deny: { message } } });
          }}
        />
      )}
    </>
  );
}
