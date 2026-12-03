import type { Terminal } from "ghostty-web";
import { pushToast } from "../../state/toasts";
import { warn } from "../primitives/send";
import { copiedSelection } from "./terminalActions";

const COPY_EMPTY = "Select terminal text to copy it.";
const COPY_FAILED = "The selection could not be copied.";
const PASTE_FAILED = "The clipboard could not be read.";
const COPIED = "Selection copied.";

export async function copyTerminalText(selection: string): Promise<void> {
  const text = copiedSelection(selection);
  if (text === "") {
    pushToast({ level: "info", text: COPY_EMPTY });
    return;
  }
  try {
    await navigator.clipboard.writeText(text);
    pushToast({ level: "success", text: COPIED });
  } catch (error) {
    warn(error);
    pushToast({ level: "error", text: COPY_FAILED });
  }
}

export async function pasteTerminal(term: Terminal | undefined): Promise<void> {
  if (!term) return;
  try {
    const text = await navigator.clipboard.readText();
    if (text !== "") term.paste(text);
    term.focus();
  } catch (error) {
    warn(error);
    pushToast({ level: "warning", text: PASTE_FAILED });
  }
}
