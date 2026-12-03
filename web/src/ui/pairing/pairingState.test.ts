import { describe, expect, it } from "vitest";
import type { ConnectionStatus } from "../../runtime/client";
import {
  CLEAR_ACTION,
  CODE_HINT,
  CODE_LABEL,
  FORGETTING_ACTION,
  FORGET_ACTION,
  PAIR_ACTION,
  PAIRING_ACCESS_DETAIL,
  PAIRING_ACCESS_TITLE,
  PAIRING_ACTION,
  PAIRING_CODE_LENGTH,
  PAIRING_HINT,
  PAIRING_PERMISSIONS,
  PAIRING_TITLE,
  pairingNote,
  RETRY_ACTION,
  THROTTLED_DETAIL,
  UNKNOWN_CODE_DETAIL,
  canForget,
  codeComplete,
  connectionCopy,
  normalizeCode,
  pairingStatus,
  problemDetail,
  retryDetail,
} from "./pairingState";

const OPEN: ConnectionStatus = {
  status: "open",
  welcome: { protocol: 1, build: "krad-web-test", run: 1 },
};

describe("connectionCopy", () => {
  it("names every connection state the way the desktop does", () => {
    expect(connectionCopy(undefined)).toEqual({ label: "Connecting…", tone: "pending" });
    expect(connectionCopy({ status: "connecting" })).toEqual({ label: "Connecting…", tone: "pending" });
    expect(connectionCopy({ status: "waiting", retryInMs: 4000 })).toEqual({
      label: "Reconnecting…",
      tone: "pending",
      detail: "Retrying in 4 s",
    });
    expect(connectionCopy({ status: "refused", code: "pairing", message: "that pairing code is unknown, used or expired" })).toEqual({
      label: "Could not connect",
      tone: "broken",
      detail: UNKNOWN_CODE_DETAIL,
    });
    expect(connectionCopy(OPEN)).toEqual({ label: "Connected", tone: "ready" });
    expect(connectionCopy({ status: "closed" })).toEqual({ label: "Disconnected", tone: "off" });
  });

  it("never counts a retry down to zero seconds", () => {
    expect(retryDetail(0)).toBe("Retrying in 1 s");
    expect(retryDetail(1001)).toBe("Retrying in 2 s");
    expect(retryDetail(30000)).toBe("Retrying in 30 s");
  });
});

describe("pairing problems", () => {
  it("guides expired or unknown codes to a fresh one", () => {
    expect(problemDetail("that pairing code is unknown, used or expired")).toBe(UNKNOWN_CODE_DETAIL);
    expect(problemDetail("That code expired")).toBe(UNKNOWN_CODE_DETAIL);
    expect(problemDetail("something else broke")).toBe("something else broke");
  });

  it("explains code throttling", () => {
    expect(problemDetail("too many pairing codes were tried, wait a minute")).toBe(THROTTLED_DETAIL);
  });

  it("lets a pairing problem replace the live connection state", () => {
    expect(pairingStatus(OPEN, "that pairing code is unknown, used or expired")).toEqual({
      label: "Could not connect",
      tone: "broken",
      detail: UNKNOWN_CODE_DETAIL,
    });
    expect(pairingStatus({ status: "connecting" }, undefined)).toEqual({ label: "Connecting…", tone: "pending" });
  });
});

describe("pairing actions", () => {
  it("offers forgetting once a browser has connected or been refused", () => {
    expect(canForget(OPEN)).toBe(true);
    expect(canForget({ status: "refused", code: "pairing", message: "no" })).toBe(true);
    expect(canForget({ status: "closed" })).toBe(true);
    expect(canForget({ status: "connecting" })).toBe(false);
    expect(canForget({ status: "waiting", retryInMs: 1000 })).toBe(false);
    expect(canForget(undefined)).toBe(false);
  });
});

describe("pairing code", () => {
  it("normalizes what a phone types or pastes", () => {
    expect(normalizeCode(" abcd-efgh ")).toBe("ABCDEFGH");
    expect(normalizeCode("ab cd ef gh ij")).toBe("ABCDEFGH");
    expect(normalizeCode("il0o1")).toBe("");
    expect(normalizeCode("abcd2345")).toBe("ABCD2345");
  });

  it("keeps exactly the pairing alphabet and length", () => {
    expect(PAIRING_CODE_LENGTH).toBe(8);
    expect(codeComplete("abcd-efgh")).toBe(true);
    expect(codeComplete("ABCD2345")).toBe(true);
    expect(codeComplete("ABCD234")).toBe(false);
    expect(codeComplete("")).toBe(false);
  });
});

describe("pairing copy", () => {
  it("matches the desktop's code and pairing wording", () => {
    expect(PAIRING_TITLE).toBe("Pair this browser");
    expect(PAIRING_HINT).toBe(
      "In Krad ADE on your computer, open Settings, Cloud runners, Web access and choose Pair a browser.",
    );
    expect(CODE_LABEL).toBe("Code");
    expect(CODE_HINT).toBe(
      "Scan the code with the phone's camera, or open the address and type the code. It works once, for ten minutes.",
    );
    expect(PAIR_ACTION).toBe("Pair");
    expect(PAIRING_ACTION).toBe("Pairing…");
    expect(RETRY_ACTION).toBe("Try again");
    expect(CLEAR_ACTION).toBe("Clear");
    expect(FORGET_ACTION).toBe("Forget this browser");
    expect(FORGETTING_ACTION).toBe("Forgetting…");
    expect(PAIRING_ACCESS_TITLE).toBe("What this browser can do");
    expect(PAIRING_ACCESS_DETAIL).toBe(
      "This browser can read sessions, answer agents and drive terminals. It cannot administer this computer.",
    );
    expect(PAIRING_PERMISSIONS).toEqual(["Read sessions", "Answer agents", "Drive terminals"]);
  });

  it("explains each connection state beyond the status pill", () => {
    expect(pairingNote(OPEN)).toBe(
      "This browser stays paired until you forget it here or in Settings, Cloud runners, Web access.",
    );
    expect(pairingNote({ status: "connecting" })).toBe("Checking whether this browser is already paired…");
    expect(pairingNote({ status: "waiting", retryInMs: 1000 })).toBe(
      "The computer is not reachable right now. This page keeps trying.",
    );
    expect(pairingNote({ status: "closed" })).toBe(
      "The computer is not reachable. It may be asleep or web access may be off.",
    );
    expect(pairingNote({ status: "refused", code: "pairing", message: "no" })).toBe(
      "The computer refused this browser. Make a new code in Settings, Cloud runners, Web access.",
    );
  });
});
