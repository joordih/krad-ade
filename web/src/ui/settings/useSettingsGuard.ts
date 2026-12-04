import { useRef, useState } from "react";
import { confirmDialog } from "../../state/dialogs";
import { confirmLeaveSettings } from "../../state/settings";

const TITLE = "Leave settings with unsaved changes?";
const DETAIL = "Your changes have not been saved. If you leave now, they will be discarded.";
const CONFIRM = "Discard changes";
const CANCEL = "Keep editing";

export function useSettingsGuard() {
  const [dirty, setDirty] = useState(false);
  const dirtyRef = useRef(false);

  function mark(next: boolean) {
    dirtyRef.current = next;
    setDirty(next);
  }

  async function confirm(): Promise<boolean> {
    return confirmLeaveSettings(dirtyRef.current, () =>
      confirmDialog({ title: TITLE, detail: DETAIL, confirmLabel: CONFIRM, cancelLabel: CANCEL, tone: "destructive" }),
    );
  }

  return { dirty, setDirty: mark, confirm };
}
