import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import type { ChatMessage } from "../../../protocol/ChatMessage";
import type { Prompt } from "../../../protocol/Prompt";
import type { RewindScope } from "../../../protocol/RewindScope";
import { Icon } from "../../primitives/Icon";

const TITLE = "Rewind the files too?";
const DETAIL =
  "Both choices remove the later messages. Restoring the files puts these back as they were before this message, including changes made by shell commands:";
const KEPT = "Your current files are kept, so the restore can be undone.";
const FILES = "Conversation and files";
const CONVERSATION = "Conversation only";
const CANCEL = "Cancel";

export function RewindDialog({
  message,
  onCancel,
  onRewind,
}: {
  message: ChatMessage;
  onCancel: () => void;
  onRewind: (scope: RewindScope, prompt: Prompt) => void;
}) {
  const [draft, setDraft] = useState(message.text);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onCancel]);

  const prompt = { text: draft.trim(), mentions: message.mentions };
  const empty = prompt.text.length === 0 && prompt.mentions.length === 0;

  return createPortal(
    <div className="dialog-layer">
      <button className="dialog-sheet-scrim" title={CANCEL} aria-label={CANCEL} tabIndex={-1} onClick={onCancel} />
      <div className="dialog-sheet rewind-dialog" role="dialog" aria-modal="true" aria-label={TITLE}>
        <div className="dialog-sheet-head">
          <h2 className="dialog-sheet-title">
            <Icon name="arrow-turn-backward" size="sm" tone="muted" />
            {TITLE}
          </h2>
          <button className="round dialog-sheet-close" title={CANCEL} aria-label={CANCEL} onClick={onCancel}>
            <Icon name="cancel-01" size="sm" />
          </button>
        </div>
        <div className="dialog-sheet-body">
          <p className="dialog-sheet-detail">{DETAIL}</p>
          <textarea
            className="dialog-sheet-input rewind-input"
            value={draft}
            rows={3}
            aria-label="Edit and send again"
            onChange={(event) => setDraft(event.target.value)}
          />
          <p className="dialog-sheet-detail rewind-kept">{KEPT}</p>
        </div>
        <div className="dialog-sheet-footer rewind-actions">
          <button className="dialog-sheet-button" onClick={onCancel}>
            {CANCEL}
          </button>
          <button className="dialog-sheet-button" disabled={empty} onClick={() => onRewind("conversation", prompt)}>
            {CONVERSATION}
          </button>
          <button className="dialog-sheet-button primary" disabled={empty} onClick={() => onRewind("conversation_and_files", prompt)}>
            {FILES}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
