import { useEffect, useState } from "react";
import { pushState, turnPushOff, turnPushOn, type PushState } from "../../runtime/push";
import { warn } from "../primitives/send";

const DETAILS: Record<PushState, string | undefined> = {
  unsupported: "Add Krad to your home screen to get them",
  blocked: "Blocked in this browser's settings",
  off: undefined,
  on: undefined,
};

export function useNotifications() {
  const [state, setState] = useState<PushState>("off");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    void pushState().then(setState);
  }, []);

  const available = state === "on" || state === "off";

  async function toggle() {
    if (busy || !available) return;
    setBusy(true);
    try {
      setState(state === "on" ? await turnPushOff() : await turnPushOn());
    } catch (error) {
      warn(error);
    } finally {
      setBusy(false);
    }
  }

  return { on: state === "on", available, detail: DETAILS[state], toggle };
}
