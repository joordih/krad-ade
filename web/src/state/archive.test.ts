import { describe, expect, it } from "vitest";
import type { ArchivedChat } from "../protocol/ArchivedChat";
import type { ArchivedSession } from "../protocol/ArchivedSession";
import type { ChatHome } from "../protocol/ChatHome";
import type { LooseChat } from "../protocol/LooseChat";
import type { SerdeSystemTime } from "../protocol/SerdeSystemTime";
import {
  ageLabel,
  archiveAllows,
  archiveIsEmpty,
  archiveListing,
  archiveNote,
  archivedChatDetail,
  archivedSessionChatCount,
  archivedSessionDetail,
  ARCHIVE_EMPTY_TEXT,
  ARCHIVE_NO_GROUP_TEXT,
  ARCHIVE_NO_MATCH_TEXT,
  chatsLabel,
  closedLabel,
  nowSeconds,
} from "./archive";

const GROUP = 1;
const OTHER_GROUP = 2;
const OTHER_SESSION = 9;

function at(seconds: number): SerdeSystemTime {
  return { secs_since_epoch: seconds, nanos_since_epoch: 0 };
}

function chat(terminal: number, title: string): ArchivedChat {
  return { terminal, title, harness: "ClaudeCode", resume: `resume-${terminal}` };
}

function session(
  id: number,
  name: string,
  closed: number,
  chats: ArchivedChat[] = [],
  workers: ArchivedChat[] = [],
): ArchivedSession {
  return { id, group: GROUP, name, closed: at(closed), chats, workers };
}

function loose(
  terminal: number,
  title: string,
  closed: number,
  home: ChatHome,
  sessionName = "Refunds",
  group = GROUP,
): LooseChat {
  return {
    group,
    home,
    session_name: sessionName,
    closed: at(closed),
    chat: chat(terminal, title),
  };
}

describe("ageLabel", () => {
  it("counts up from just now through years", () => {
    expect(ageLabel(0)).toBe("just now");
    expect(ageLabel(59)).toBe("just now");
    expect(ageLabel(60)).toBe("1 min ago");
    expect(ageLabel(3599)).toBe("59 min ago");
    expect(ageLabel(3600)).toBe("1 h ago");
    expect(ageLabel(86_399)).toBe("23 h ago");
    expect(ageLabel(86_400)).toBe("1 d ago");
    expect(ageLabel(2_591_999)).toBe("29 d ago");
    expect(ageLabel(2_592_000)).toBe("1 mo ago");
    expect(ageLabel(31_535_999)).toBe("12 mo ago");
    expect(ageLabel(31_536_000)).toBe("1 y ago");
    expect(ageLabel(63_072_000)).toBe("2 y ago");
  });
});

describe("closedLabel", () => {
  it("says when the thing closed", () => {
    expect(closedLabel(at(100), 100)).toBe("closed just now");
    expect(closedLabel(at(100), 100 + 2 * 86_400)).toBe("closed 2 d ago");
  });

  it("treats a future closure as just now", () => {
    expect(closedLabel(at(200), 100)).toBe("closed just now");
  });
});

describe("chatsLabel", () => {
  it("uses the singular only for one chat", () => {
    expect(chatsLabel(0)).toBe("0 chats");
    expect(chatsLabel(1)).toBe("1 chat");
    expect(chatsLabel(3)).toBe("3 chats");
  });
});

describe("archivedSessionDetail", () => {
  it("counts chats and workers and says when it closed", () => {
    const archived = session(1, "Refunds", 100, [chat(10, "one"), chat(11, "two")], [chat(12, "three")]);
    expect(archivedSessionChatCount(archived)).toBe(3);
    expect(archivedSessionDetail(archived, 100 + 2 * 86_400)).toBe("3 chats · closed 2 d ago");
  });
});

describe("archivedChatDetail", () => {
  it("says only when the chat closed", () => {
    expect(archivedChatDetail(loose(1, "retry", 100, { archived: 5 }), 100 + 3 * 3600)).toBe(
      "closed 3 h ago",
    );
  });
});

describe("archiveListing", () => {
  const archive = {
    sessions: [
      session(1, "Refunds", 5, [chat(10, "Fix refund retry")], [chat(11, "Release notes")]),
      session(2, "Webhooks", 1, [chat(12, "Debug webhook")]),
    ],
    chats: [
      loose(20, "unrelated follow-up", 4, { archived: 1 }),
      loose(21, "Old payments", 3, { open: OTHER_SESSION }, "Payments"),
      loose(22, "Older invoices", 2, { open: OTHER_SESSION }, "Payments"),
      loose(23, "Forgotten", 6, "gone", "Gone"),
      loose(24, "Elsewhere", 1, "gone", "Elsewhere", OTHER_GROUP),
    ],
  };

  it("lists a group's sessions newest first with their archived chats", () => {
    const listed = archiveListing(archive, GROUP, "");
    expect(listed.sessions.map((entry) => entry.session.name)).toEqual(["Refunds", "Webhooks"]);
    expect(listed.sessions[0]?.chats.map((item) => item.chat.title)).toEqual(["unrelated follow-up"]);
    expect(listed.sessions[1]?.chats).toEqual([]);
  });

  it("groups chats whose session is still open under that session's name", () => {
    const listed = archiveListing(archive, GROUP, "");
    expect(listed.open).toEqual([
      {
        session: OTHER_SESSION,
        name: "Payments",
        chats: [
          expect.objectContaining({ chat: expect.objectContaining({ title: "Old payments" }) }),
          expect.objectContaining({ chat: expect.objectContaining({ title: "Older invoices" }) }),
        ],
      },
    ]);
  });

  it("lists chats with no remaining session as closed chats", () => {
    const listed = archiveListing(archive, GROUP, "");
    expect(listed.gone.map((item) => item.chat.title)).toEqual(["Forgotten"]);
  });

  it("keeps a session when its name or one of its chats matches", () => {
    const named = archiveListing(archive, GROUP, "retry");
    expect(named.sessions.map((entry) => entry.session.name)).toEqual(["Refunds"]);
    expect(named.sessions[0]?.chats.map((item) => item.chat.title)).toEqual(["unrelated follow-up"]);

    const byChat = archiveListing(archive, GROUP, "unrelated");
    expect(byChat.sessions.map((entry) => entry.session.name)).toEqual(["Refunds"]);
    expect(byChat.sessions[0]?.chats.map((item) => item.chat.title)).toEqual(["unrelated follow-up"]);
  });

  it("drops a session whose chats do not match", () => {
    const listed = archiveListing(archive, GROUP, "nothing here");
    expect(archiveIsEmpty(listed)).toBe(true);
  });

  it("narrows open shelves and gone chats to the matching chats", () => {
    const invoices = archiveListing(archive, GROUP, "invoices");
    expect(invoices.sessions).toEqual([]);
    expect(invoices.open[0]?.chats.map((item) => item.chat.title)).toEqual(["Older invoices"]);
    expect(invoices.gone).toEqual([]);

    const forgotten = archiveListing(archive, GROUP, "forgotten");
    expect(forgotten.gone.map((item) => item.chat.title)).toEqual(["Forgotten"]);
  });

  it("never repeats an archived chat as a loose chat", () => {
    const listed = archiveListing(archive, GROUP, "unrelated");
    expect(listed.gone).toEqual([]);
    expect(listed.open).toEqual([]);
  });

  it("keeps groups apart and tolerates unknown groups", () => {
    const other = archiveListing(archive, OTHER_GROUP, "");
    expect(other.sessions).toEqual([]);
    expect(other.open).toEqual([]);
    expect(other.gone.map((item) => item.chat.title)).toEqual(["Elsewhere"]);
    expect(archiveIsEmpty(archiveListing(archive, 99, ""))).toBe(true);
  });

  it("is empty without an archive", () => {
    expect(archiveIsEmpty(archiveListing(undefined, GROUP, ""))).toBe(true);
  });
});

describe("archiveNote", () => {
  it("explains an empty archive and an empty search differently", () => {
    expect(archiveNote("")).toBe(ARCHIVE_EMPTY_TEXT);
    expect(archiveNote("   ")).toBe(ARCHIVE_EMPTY_TEXT);
    expect(archiveNote("retry")).toBe(ARCHIVE_NO_MATCH_TEXT);
  });
});

describe("archive guidance", () => {
  it("names the group the archive needs", () => {
    expect(ARCHIVE_NO_GROUP_TEXT).toBe("Select a group to open its Archive");
  });
});

describe("nowSeconds", () => {
  it("turns milliseconds into whole seconds", () => {
    expect(nowSeconds(1_234_567)).toBe(1234);
  });
});

describe("archiveAllows", () => {
  it("needs drive to change archived state", () => {
    expect(archiveAllows([])).toBe(false);
    expect(archiveAllows(["read", "answer"])).toBe(false);
    expect(archiveAllows(["read", "answer", "drive"])).toBe(true);
  });
});
