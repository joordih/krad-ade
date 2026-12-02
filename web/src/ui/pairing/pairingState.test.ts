import { describe, expect, it } from "vitest";
import type { ConnectionStatus } from "../../runtime/client";
import {
  CODE_HINT,
  CODE_LABEL,
  PAIR_ACTION,
  PAIRING_ACTION,
  PAIRING_CODE_LENGTH,
  PAIRING_HINT,
  PAIRING_TITLE,
  codeComplete,
  connectionCopy,
  normalizeCode,
  pairingStatus,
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
      detail: "that pairing code is unknown, used or expired",
    });
    expect(connectionCopy(OPEN)).toEqual({ label: "Connected", tone: "ready" });
    expect(connectionCopy({ status: "closed" })).toEqual({ label: "Disconnected", tone: "off" });
  });

  it("never counts a retry down to zero seconds", () => {
    expect(retryDetail(0)).toBe("Retrying in 1 s");
    expect(retryDetail(1001)).toBe("Retrying in 2 s");
    expect(retryDetail(30000)).toBe("Retrying in 30 s");
  });

  it("lets a pairing problem replace the live connection state", () => {
    expect(pairingStatus(OPEN, "that pairing code is unknown, used or expired")).toEqual({
      label: "Could not connect",
      tone: "broken",
      detail: "that pairing code is unknown, used or expired",
    });
    expect(pairingStatus({ status: "connecting" }, undefined)).toEqual({ label: "Connecting…", tone: "pending" });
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
  });
});
