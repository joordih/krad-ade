import { useEffect } from "react";
import { createPortal } from "react-dom";
import type { CloudDraftId } from "../../protocol/CloudDraftId";
import type { PatchAnswer } from "../../protocol/PatchAnswer";
import { Icon } from "../primitives/Icon";

const TITLE = "Bring your uncommitted changes?";
const DETAIL =
  "The cloud session starts from the group's branch on its remote. Your uncommitted changes, new files included, can be applied there as a patch.";
const BRING = "Bring them";
const LEAVE = "Leave them";
const CANCEL = "Cancel";

export function CloudPatchSheet({ draft, onAnswer }: { draft: CloudDraftId; onAnswer: (draft: CloudDraftId, answer: PatchAnswer) => void }) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onAnswer(draft, "cancel");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [draft, onAnswer]);

  return createPortal(
    <div className="dialog-layer">
      <button className="dialog-sheet-scrim" aria-label={CANCEL} onClick={() => onAnswer(draft, "cancel")} />
      <div className="dialog-sheet cloud-patch-sheet" role="dialog" aria-modal="true" aria-labelledby="cloud-patch-title">
        <div className="dialog-sheet-head">
          <h2 className="dialog-sheet-title" id="cloud-patch-title">
            {TITLE}
          </h2>
          <button className="round dialog-sheet-close" title={CANCEL} aria-label={CANCEL} onClick={() => onAnswer(draft, "cancel")}>
            <Icon name="cancel-01" size="sm" />
          </button>
        </div>
        <div className="dialog-sheet-body">
          <p className="dialog-sheet-detail">{DETAIL}</p>
        </div>
        <div className="dialog-sheet-footer cloud-patch-footer">
          <button className="dialog-sheet-button" onClick={() => onAnswer(draft, "cancel")}>
            {CANCEL}
          </button>
          <button className="dialog-sheet-button" onClick={() => onAnswer(draft, "leave")}>
            {LEAVE}
          </button>
          <button className="dialog-sheet-button primary" onClick={() => onAnswer(draft, "bring")}>
            {BRING}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
