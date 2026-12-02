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
export const PAIRING_CODE_LENGTH = 8;
export const PAIRING_CODE_ALPHABET = "ABCDEFGHJKMNPQRSTUVWXYZ23456789";

const CONNECTING_LABEL = "Connecting…";
const CONNECTED_LABEL = "Connected";
const RECONNECTING_LABEL = "Reconnecting…";
const DISCONNECTED_LABEL = "Disconnected";
const FAILED_LABEL = "Could not connect";
const RETRY_MIN_SECONDS = 1;
const MILLIS_PER_SECOND = 1000;

const CODE_STRIP = new RegExp(`[^${PAIRING_CODE_ALPHABET}]`, "g");

export function retryDetail(retryInMs: number): string {
  const seconds = Math.max(RETRY_MIN_SECONDS, Math.ceil(retryInMs / MILLIS_PER_SECOND));
  return `Retrying in ${seconds} s`;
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
      return { label: FAILED_LABEL, tone: "broken", detail: status.message };
    case "closed":
      return { label: DISCONNECTED_LABEL, tone: "off" };
  }
  return { label: CONNECTING_LABEL, tone: "pending" };
}

export function pairingStatus(status: ConnectionStatus, problem: string | undefined): ConnectionCopy {
  if (problem) return { label: FAILED_LABEL, tone: "broken", detail: problem };
  return connectionCopy(status);
}

export function normalizeCode(raw: string): string {
  return raw.toUpperCase().replace(CODE_STRIP, "").slice(0, PAIRING_CODE_LENGTH);
}

export function codeComplete(code: string): boolean {
  return normalizeCode(code).length === PAIRING_CODE_LENGTH;
}
