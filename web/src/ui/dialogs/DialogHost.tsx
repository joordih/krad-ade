import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { cancelLabelOf, confirmLabelOf, dialogs, promptError } from "../../state/dialogs";
import { DialogSheet } from "./DialogSheet";

export function DialogHost() {
  const state = useSyncExternalStore(dialogs.subscribe, dialogs.snapshot);
  const current = state.current;
  const [draft, setDraft] = useState("");
  const confirmButton = useRef<HTMLButtonElement | null>(null);

  const error = promptError(current, draft);
  const confirmDisabled = error !== undefined;

  useEffect(() => {
    setDraft(current?.kind === "prompt" ? (current.options.initialValue ?? "") : "");
    if (current?.kind === "confirm") confirmButton.current?.focus();
  }, [current?.id, current?.kind]);

  useEffect(() => {
    if (!current) return undefined;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        dialogs.answer(false);
        return;
      }
      if (event.key !== "Enter" || event.isComposing) return;
      const target = event.target as HTMLElement | null;
      if (target?.closest("button")) return;
      if (promptError(current, draft) !== undefined) return;
      event.preventDefault();
      dialogs.answer(true, current.kind === "prompt" ? draft : "");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [current, draft]);

  if (!current) return null;

  const cancel = () => dialogs.answer(false);
  const confirm = () => {
    if (confirmDisabled) return;
    dialogs.answer(true, current.kind === "prompt" ? draft : "");
  };
  const options = current.options;

  return createPortal(
    <div className="dialog-layer">
      <button
        className="dialog-sheet-scrim"
        title={cancelLabelOf(options)}
        aria-label={cancelLabelOf(options)}
        tabIndex={-1}
        onClick={cancel}
      />
      <DialogSheet
        title={options.title}
        detail={options.detail}
        tone={options.tone ?? "default"}
        confirmLabel={confirmLabelOf(options)}
        cancelLabel={cancelLabelOf(options)}
        confirmDisabled={confirmDisabled}
        confirmRef={confirmButton}
        onConfirm={confirm}
        onCancel={cancel}
      >
        {current.kind === "prompt" && (
          <>
            <input
              className="dialog-sheet-input"
              aria-label={options.title}
              placeholder={current.options.placeholder}
              value={draft}
              autoFocus
              onChange={(event) => setDraft(event.target.value)}
            />
            {error !== undefined && <p className="dialog-sheet-error">{error}</p>}
          </>
        )}
      </DialogSheet>
    </div>,
    document.body,
  );
}
