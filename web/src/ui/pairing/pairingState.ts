import type { ConnectionStatus } from "../../runtime/client";

export type ConnectionTone = "ready" | "pending" | "off" | "broken";

export type ConnectionRole = "alert" | "status";

export type ConnectionCopy = {
  label: string;
  tone: ConnectionTone;
  detail?: string;
};

export const PAIRING_TITLE = "Pair this browser";
export const NOT_PAIRED_LABEL = "Not paired";
export const NOT_PAIRED_NOTE =
  "This browser is not paired yet. Enter a code from Krad ADE on your computer.";
export const PAIRING_HINT =
  "In Krad ADE on your computer, open Settings, Cloud runners, Web access and choose Pair a browser.";
export const CODE_LABEL = "Code";
export const CODE_PLACEHOLDER = "CODE";
export const CODE_HINT =
  "Scan the code with the phone's camera, or open the address and type the code. It works once, for ten minutes.";
export const PAIR_ACTION = "Pair";
export const PAIRING_ACTION = "Pairing…";
export const RETRY_ACTION = "Try again";
export const CLEAR_ACTION = "Clear";
export const FORGET_ACTION = "Forget this browser";
export const FORGETTING_ACTION = "Forgetting…";
export const PAIRING_CODE_LENGTH = 8;
export const PAIRING_CODE_ALPHABET = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";
export const UNKNOWN_CODE_DETAIL =
  "That code is unknown, used or expired. Make a new code in Settings, Cloud runners, Web access.";
export const THROTTLED_DETAIL = "Too many codes were tried. Wait a minute, then try again.";
export const REVOKED_DETAIL =
  "This browser was forgotten on the computer. Make a new code in Settings, Cloud runners, Web access.";
export const ACCESS_DENIED_DETAIL =
  "This browser's pairing does not allow that. Make a new code with read, answer and drive access.";
export const PAIRING_ACCESS_TITLE = "What this browser can do";
export const PAIRING_ACCESS_DETAIL =
  "This browser can read sessions, answer agents and drive terminals. It cannot administer this computer.";
export const PAIRING_PERMISSIONS = ["Read sessions", "Answer agents", "Drive terminals"] as const;

const CONNECTING_LABEL = "Connecting…";
const CONNECTED_LABEL = "Connected";
const RECONNECTING_LABEL = "Reconnecting…";
const DISCONNECTED_LABEL = "Disconnected";
const FAILED_LABEL = "Could not connect";
const INCOMPATIBLE_LABEL = "Update needed";
const INCOMPATIBLE_NOTE = "This web client and the computer cannot work together. Update Krad ADE and reload this page.";
const RETRY_MIN_SECONDS = 1;
const MILLIS_PER_SECOND = 1000;
const UNKNOWN_WORDS = ["unknown", "expired", "used"];
const THROTTLED_WORDS = ["too many"];
const REVOKED_WORDS = ["not paired", "revoked", "forgotten"];
const DENIED_WORDS = ["does not allow", "not allowed", "forbidden"];

const CODE_STRIP = new RegExp(`[^${PAIRING_CODE_ALPHABET}]`, "g");

export function retryDetail(retryInMs: number, elapsedMs = 0): string {
  const left = Math.max(0, retryInMs - elapsedMs);
  const seconds = Math.max(RETRY_MIN_SECONDS, Math.ceil(left / MILLIS_PER_SECOND));
  return `Retrying in ${seconds} s`;
}

export function problemDetail(message: string): string {
  const lowered = message.toLowerCase();
  if (UNKNOWN_WORDS.some((word) => lowered.includes(word))) return UNKNOWN_CODE_DETAIL;
  if (THROTTLED_WORDS.some((words) => lowered.includes(words))) return THROTTLED_DETAIL;
  if (REVOKED_WORDS.some((word) => lowered.includes(word))) return REVOKED_DETAIL;
  if (DENIED_WORDS.some((words) => lowered.includes(words))) return ACCESS_DENIED_DETAIL;
  return message;
}

export function connectionRole(copy: ConnectionCopy): ConnectionRole {
  return copy.tone === "broken" ? "alert" : "status";
}

export function connectionCopy(status: ConnectionStatus | undefined, retryElapsedMs = 0): ConnectionCopy {
  if (!status) return { label: CONNECTING_LABEL, tone: "pending" };
  switch (status.status) {
    case "open":
      return { label: CONNECTED_LABEL, tone: "ready" };
    case "connecting":
      return { label: CONNECTING_LABEL, tone: "pending" };
    case "waiting":
      return { label: RECONNECTING_LABEL, tone: "pending", detail: retryDetail(status.retryInMs, retryElapsedMs) };
    case "refused":
      return { label: FAILED_LABEL, tone: "broken", detail: problemDetail(status.message) };
    case "closed":
      return { label: DISCONNECTED_LABEL, tone: "off" };
    case "incompatible":
      return { label: INCOMPATIBLE_LABEL, tone: "broken", detail: status.message };
  }
  return { label: CONNECTING_LABEL, tone: "pending" };
}

export function pairingStatus(
  status: ConnectionStatus,
  problem: string | undefined,
  retryElapsedMs = 0,
  paired = true,
): ConnectionCopy {
  if (problem) return { label: FAILED_LABEL, tone: "broken", detail: problemDetail(problem) };
  if (!paired && status.status === "open") return { label: NOT_PAIRED_LABEL, tone: "off" };
  return connectionCopy(status, retryElapsedMs);
}

export function pairingNote(status: ConnectionStatus, paired = true): string {
  if (!paired && status.status === "open") return NOT_PAIRED_NOTE;
  switch (status.status) {
    case "open":
      return "This browser stays paired until you forget it here or in Settings, Cloud runners, Web access.";
    case "connecting":
      return "Checking whether this browser is already paired…";
    case "waiting":
      return "The computer is not reachable right now. This page keeps trying.";
    case "closed":
      return "The computer is not reachable. It may be asleep or web access may be off.";
    case "refused": {
      const detail = problemDetail(status.message);
      if (detail === REVOKED_DETAIL)
        return "The computer forgot this browser. Make a new code in Settings, Cloud runners, Web access.";
      if (detail === ACCESS_DENIED_DETAIL)
        return "This browser's pairing is limited. Make a new code with read, answer and drive access.";
      if (detail === THROTTLED_DETAIL)
        return "The computer is refusing codes for a minute. Wait, then try again.";
      return "The computer refused this browser. Make a new code in Settings, Cloud runners, Web access.";
    }
    case "incompatible":
      return INCOMPATIBLE_NOTE;
  }
}

export function canForget(status: ConnectionStatus | undefined): boolean {
  if (!status) return false;
  return status.status === "open" || status.status === "refused" || status.status === "closed";
}

export function normalizeCode(raw: string): string {
  return raw.toUpperCase().replace(CODE_STRIP, "").slice(0, PAIRING_CODE_LENGTH);
}

export function codeComplete(code: string): boolean {
  return normalizeCode(code).length === PAIRING_CODE_LENGTH;
}
