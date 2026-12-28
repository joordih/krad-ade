import { useEffect, useState } from "react";
import { pushToast } from "../../state/toasts";
import { warn } from "../primitives/send";
import { Mark } from "./marks";

const FEEDBACK_MS = 2000;
const COPY_FAILED = "The text could not be copied.";

export function CopyButton({ label, text, small = false }: { label: string; text: string; small?: boolean }) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), FEEDBACK_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
    } catch (error) {
      warn(error);
      pushToast({ level: "error", text: COPY_FAILED });
    }
  }

  return (
    <button className={small ? "message-action small" : "message-action"} title={label} aria-label={label} onClick={() => void copy()}>
      <Mark name={copied ? "check" : "copy"} />
    </button>
  );
}
