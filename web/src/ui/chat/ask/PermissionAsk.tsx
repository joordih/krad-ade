import { useState } from "react";
import type { FileEdit } from "../../../protocol/FileEdit";
import type { ToolKind } from "../../../protocol/ToolKind";
import { answerAskCommand } from "../../../state/commands/chat";
import { REASON_PLACEHOLDER } from "./askWording";
import { NoteField } from "./NoteField";
import { ToolDetails } from "./ToolDetails";
import type { AskProps } from "./types";

const ALLOW_ONCE = "Allow once";
const ALWAYS = "Always";
const DENY = "Deny…";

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
  const { edit } = permission;
  return (
    <>
      <ToolDetails title={permission.title} summary={permission.summary || (edit ? "" : permission.tool)} edits={edit ? [edit] : []} />
      <div className="choices">
        <button className="button primary" onClick={() => send(answerAskCommand(chat, ask, "allow"))}>
          {ALLOW_ONCE}
        </button>
        {canAllowAlways && (
          <button className="button" onClick={() => send(answerAskCommand(chat, ask, "allow_always"))}>
            {ALWAYS}
          </button>
        )}
        <button className="button quiet" aria-expanded={denying} onClick={() => setDenying(!denying)}>
          {DENY}
        </button>
      </div>
      {denying && (
        <NoteField
          placeholder={REASON_PLACEHOLDER}
          wide={wide}
          onCancel={() => setDenying(false)}
          onSend={(message) => {
            setDenying(false);
            send(answerAskCommand(chat, ask, { deny: { message } }));
          }}
        />
      )}
    </>
  );
}
