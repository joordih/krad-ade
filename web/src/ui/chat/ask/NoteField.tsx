import { useState, type KeyboardEvent } from "react";
import { NOTE_HINT } from "./askWording";

export function NoteField({
  placeholder,
  onSend,
  onCancel,
}: {
  placeholder: string;
  wide: boolean;
  onSend: (message: string) => void;
  onCancel?: () => void;
}) {
  const [text, setText] = useState("");
  const send = () => onSend(text.trim());
  const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Escape" && onCancel) {
      event.preventDefault();
      onCancel();
      return;
    }
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      send();
    }
  };
  return (
    <div className="note">
      <textarea value={text} onChange={(event) => setText(event.target.value)} onKeyDown={keyDown} placeholder={placeholder} rows={2} autoFocus />
      <div className="note-bar">
        <span className="note-hint">{NOTE_HINT}</span>
        <button className="button primary" onClick={send}>
          Send
        </button>
      </div>
    </div>
  );
}
