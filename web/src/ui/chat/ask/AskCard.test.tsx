import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { ChatAsk } from "../../../protocol/ChatAsk";
import { AskCard } from "./AskCard";

const emptyQuestions: ChatAsk = {
  chat: { environment: "main", terminal: 1 },
  ask: 1,
  kind: { questions: [] },
  can_allow_always: false,
};

describe("pending questions", () => {
  it("keeps a malformed request dismissible and a running agent stoppable", () => {
    const html = renderToStaticMarkup(
      <AskCard ask={emptyQuestions} pending={2} send={vi.fn()} wide={false} onStop={vi.fn()} />,
    );
    expect(html).toContain("2 pending");
    expect(html).toContain(">Decline</button>");
    expect(html).toContain(">Stop</button>");
  });

  it("does not offer an interrupt without drive access", () => {
    const html = renderToStaticMarkup(<AskCard ask={emptyQuestions} pending={1} send={vi.fn()} wide />);
    expect(html).toContain(">Decline</button>");
    expect(html).not.toContain(">Stop</button>");
  });
});
