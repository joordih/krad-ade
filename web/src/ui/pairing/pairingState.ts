import type { ConnectionStatus } from "../../runtime/client";

export type ConnectionTone = "ready" | "pending" | "off" | "broken";

export type ConnectionCopy = {
  label: string;
  tone: ConnectionTone;
  detail?: string;
};

export const PAIRING_TITLE = "Pair this browser";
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
export const PAIRING_ACCESS_TITLE = "What this browser can do";
export const PAIRING_ACCESS_DETAIL =
  "This browser can read sessions, answer agents and drive terminals. It cannot administer this computer.";
export const PAIRING_PERMISSIONS = ["Read sessions", "Answer agents", "Drive terminals"] as const;

const CONNECTING_LABEL = "Connecting…";
const CONNECTED_LABEL = "Connected";
const RECONNECTING_LABEL = "Reconnecting…";
const DISCONNECTED_LABEL = "Disconnected";
const FAILED_LABEL = "Could not connect";
const RETRY_MIN_SECONDS = 1;
const MILLIS_PER_SECOND = 1000;
const UNKNOWN_WORDS = ["unknown", "expired", "used"];
const THROTTLED_WORDS = ["too many"];

const CODE_STRIP = new RegExp(`[^${PAIRING_CODE_ALPHABET}]`, "g");

export function retryDetail(retryInMs: number): string {
  const seconds = Math.max(RETRY_MIN_SECONDS, Math.ceil(retryInMs / MILLIS_PER_SECOND));
  return `Retrying in ${seconds} s`;
}

export function problemDetail(message: string): string {
  const lowered = message.toLowerCase();
  if (UNKNOWN_WORDS.some((word) => lowered.includes(word))) return UNKNOWN_CODE_DETAIL;
  if (THROTTLED_WORDS.some((words) => lowered.includes(words))) return THROTTLED_DETAIL;
  return message;
}

export function connectionCopy(status: ConnectionStatus | undefined): ConnectionCopy {
  if (!status) return { label: CONNECTING_LABEL, tone: "pending" };
  switch (status.status) {
    case "open":
      return { label: CONNECTED_LABEL, tone: "ready" };
    case "connecting":
      return { label: CONNECTING_LABEL, tone: "pending" };
    case "waiting":
      return { label: RECONNECTING_LABEL, tone: "pending", detail: retryDetail(status.retryInMs) };
    case "refused":
      return { label: FAILED_LABEL, tone: "broken", detail: problemDetail(status.message) };
    case "closed":
      return { label: DISCONNECTED_LABEL, tone: "off" };
  }
  return { label: CONNECTING_LABEL, tone: "pending" };
}

export function pairingStatus(status: ConnectionStatus, problem: string | undefined): ConnectionCopy {
  if (problem) return { label: FAILED_LABEL, tone: "broken", detail: problemDetail(problem) };
  return connectionCopy(status);
}

export function pairingNote(status: ConnectionStatus): string {
  switch (status.status) {
    case "open":
      return "This browser stays paired until you forget it here or in Settings, Cloud runners, Web access.";
    case "connecting":
      return "Checking whether this browser is already paired…";
    case "waiting":
      return "The computer is not reachable right now. This page keeps trying.";
    case "closed":
      return "The computer is not reachable. It may be asleep or web access may be off.";
    case "refused":
      return "The computer refused this browser. Make a new code in Settings, Cloud runners, Web access.";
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
