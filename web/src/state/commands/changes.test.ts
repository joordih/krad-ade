import { describe, expect, it } from "vitest";
import type { FilePatch } from "../../protocol/FilePatch";
import {
  acceptChangesCommand,
  captureSessionChangesCommand,
  changesCommand,
  readSessionChangesCommand,
  restartSessionChangesCommand,
  revertChangesCommand,
  toggleReviewedCommands,
  unacceptChangesCommand,
} from "./changes";

const patch = { path: "a.ts", status: "modified", old_id: null, new_id: null, fingerprint: 1 } as FilePatch;

describe("changes commands", () => {
  it("names the environment and the session on every request", () => {
    expect(changesCommand("main", 2, { verb: "read" })).toEqual({
      area: "changes",
      environment: "main",
      session: 2,
      act: { verb: "read" },
    });
  });

  it("reads, captures and restarts the session baseline", () => {
    expect(readSessionChangesCommand("main", 2)).toMatchObject({ act: { verb: "read" } });
    expect(captureSessionChangesCommand("main", 2)).toMatchObject({ act: { verb: "capture" } });
    expect(restartSessionChangesCommand("main", 2)).toMatchObject({ act: { verb: "restart" } });
  });

  it("reverts a whole file or one hunk", () => {
    expect(revertChangesCommand("main", 2, patch, null)).toEqual({
      area: "changes",
      environment: "main",
      session: 2,
      act: { verb: "revert", patch, hunk: null },
    });
    expect(revertChangesCommand("main", 2, patch, 7)).toMatchObject({ act: { hunk: 7 } });
  });

  it("accepts and unaccepts fingerprints", () => {
    expect(acceptChangesCommand("main", 2, [4, 8])).toMatchObject({ act: { verb: "accept", hunks: [4, 8] } });
    expect(unacceptChangesCommand("main", 2, [4])).toMatchObject({ act: { verb: "unaccept", hunks: [4] } });
    expect(toggleReviewedCommands("main", 2, [4], true)).toMatchObject({ act: { verb: "unaccept" } });
    expect(toggleReviewedCommands("main", 2, [4], false)).toMatchObject({ act: { verb: "accept" } });
  });
});
