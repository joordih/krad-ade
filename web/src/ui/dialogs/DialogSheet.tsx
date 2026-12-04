import type { ReactNode, Ref } from "react";
import type { DialogTone } from "../../state/dialogs";
import { Icon } from "../primitives/Icon";

export const DIALOG_TITLE_ID = "dialog-sheet-title";

export function DialogSheet({
  title,
  detail,
  tone,
  confirmLabel,
  cancelLabel,
  confirmDisabled = false,
  confirmRef,
  onConfirm,
  onCancel,
  children,
}: {
  title: string;
  detail?: string;
  tone: DialogTone;
  confirmLabel: string;
  cancelLabel: string;
  confirmDisabled?: boolean;
  confirmRef?: Ref<HTMLButtonElement>;
  onConfirm: () => void;
  onCancel: () => void;
  children?: ReactNode;
}) {
  return (
    <div className="dialog-sheet" role="dialog" aria-modal="true" aria-labelledby={DIALOG_TITLE_ID}>
      <div className="dialog-sheet-head">
        <h2 className="dialog-sheet-title" id={DIALOG_TITLE_ID}>
          {title}
        </h2>
        <button className="round dialog-sheet-close" title={cancelLabel} aria-label={cancelLabel} onClick={onCancel}>
          <Icon name="cancel-01" size="sm" />
        </button>
      </div>
      <div className="dialog-sheet-body">
        {detail !== undefined && <p className="dialog-sheet-detail">{detail}</p>}
        {children}
      </div>
      <div className="dialog-sheet-footer">
        <button className="dialog-sheet-button" onClick={onCancel}>
          {cancelLabel}
        </button>
        <button
          ref={confirmRef}
          className={`dialog-sheet-button ${tone === "destructive" ? "destructive" : "primary"}`}
          disabled={confirmDisabled}
          onClick={onConfirm}
        >
          {confirmLabel}
        </button>
      </div>
    </div>
  );
}
