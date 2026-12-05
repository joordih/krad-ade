import { useState } from "react";
import type { FileEdit } from "../../../protocol/FileEdit";
import type { ToolKind } from "../../../protocol/ToolKind";
import { EditDiff } from "../transcript/EditDiff";
import { REASON_PLACEHOLDER, toolQuestion } from "./askWording";
import { NoteField } from "./NoteField";
import type { AskProps } from "./types";

export function PermissionAsk({
  chat,
  ask,
  send,
  wide,
  permission,
  canAllowAlways,
}: AskProps & {
  permission: { tool: string; kind: ToolKind; summary: string; title: string | null; edit: FileEdit | null };
  canAllowAlways: boolean;
}) {
  const [denying, setDenying] = useState(false);
  return (
    <div className="ask-card">
      <span className="title">{permission.title ?? toolQuestion(permission.tool, permission.kind)}</span>
      {permission.edit ? <EditDiff edit={permission.edit} showPath /> : <pre>{permission.summary}</pre>}
      {permission.edit && permission.title && <span className="ask-detail">{permission.title}</span>}
      <div className="choices">
        <button className="button primary" onClick={() => send({ area: "chat", verb: "answer_ask", chat, ask, answer: "allow" })}>
          Allow once
        </button>
        {canAllowAlways && (
          <button className="button" onClick={() => send({ area: "chat", verb: "answer_ask", chat, ask, answer: "allow_always" })}>
            Always allow
          </button>
        )}
        <button className="button" onClick={() => setDenying(true)}>
          Deny…
        </button>
      </div>
      {denying && (
        <NoteField
          placeholder={REASON_PLACEHOLDER}
          wide={wide}
          onCancel={() => setDenying(false)}
          onSend={(message) => {
            setDenying(false);
            send({ area: "chat", verb: "answer_ask", chat, ask, answer: { deny: { message } } });
          }}
        />
      )}
    </div>
  );
}
