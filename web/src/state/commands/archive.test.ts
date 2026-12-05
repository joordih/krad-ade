import { describe, expect, it } from "vitest";
import {
  deleteArchivedChatCommand,
  deleteArchivedSessionCommand,
  reopenArchivedChatCommand,
  reopenArchivedSessionCommand,
} from "./archive";

describe("reopenArchivedSessionCommand", () => {
  it("asks the environment to reopen a closed session", () => {
    expect(reopenArchivedSessionCommand("krad", 7)).toEqual({
      area: "session",
      environment: "krad",
      edit: { verb: "reopen", archived: 7 },
    });
  });
});

describe("deleteArchivedSessionCommand", () => {
  it("asks the environment to delete a closed session for good", () => {
    expect(deleteArchivedSessionCommand("krad", 7)).toEqual({
      area: "session",
      environment: "krad",
      edit: { verb: "delete_archived", archived: 7 },
    });
  });
});

describe("reopenArchivedChatCommand", () => {
  it("asks the environment to reopen a closed chat", () => {
    expect(reopenArchivedChatCommand("krad", 42)).toEqual({
      area: "node",
      environment: "krad",
      edit: { verb: "reopen_archived_chat", terminal: 42 },
    });
  });
});

describe("deleteArchivedChatCommand", () => {
  it("asks the environment to delete a closed chat for good", () => {
    expect(deleteArchivedChatCommand("krad", 42)).toEqual({
      area: "node",
      environment: "krad",
      edit: { verb: "delete_archived_chat", terminal: 42 },
    });
  });
});
