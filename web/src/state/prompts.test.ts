import { describe, expect, it } from "vitest";
import type { HostPrompt } from "../protocol/HostPrompt";
import type { PendingPrompt } from "../protocol/PendingPrompt";
import {
  askedBy,
  EMPTY_PROMPTS,
  promptAnswerCommand,
  promptCancelCommand,
  promptEnded,
  promptRaised,
  signInAnswerCommand,
  signInAsked,
  signInSettled,
  signInTitle,
} from "./prompts";

const choice: PendingPrompt = {
  prompt: 3,
  spec: {
    title: "Deploy?",
    timeout_secs: 300,
    when_nobody: "wait",
    form: "choice",
    items: [{ id: "yes", title: "Deploy" }],
    allow_other: false,
    asker: "agent",
    environment: "main",
    terminal: 4,
  },
};

const secret: PendingPrompt = {
  prompt: 4,
  spec: { title: "Password", timeout_secs: 300, when_nobody: "wait", form: "text", secret: true, asker: "git" },
};

const hostKey: HostPrompt = {
  prompt: 9,
  asker: { asker: "host", destination: "me@devbox" },
  kind: "confirm",
  text: "Are you sure you want to continue connecting (yes/no)?",
};

describe("prompts", () => {
  it("keeps one entry per prompt and forgets it when it ends", () => {
    const raised = promptRaised(promptRaised(EMPTY_PROMPTS, choice), choice);
    expect(raised.asked).toHaveLength(1);
    expect(promptEnded(raised, 3).asked).toHaveLength(0);
    const asked = signInAsked(EMPTY_PROMPTS, hostKey);
    expect(signInSettled(asked, 9).signIns).toHaveLength(0);
  });

  it("answers a secret through its own verb and a host key with yes", () => {
    expect(promptAnswerCommand(choice, { reply: "chosen", id: "yes" })).toMatchObject({ verb: "answer" });
    expect(promptAnswerCommand(secret, { reply: "text", text: "hunter2" })).toMatchObject({ verb: "answer_secret" });
    expect(promptCancelCommand(3)).toEqual({ area: "prompt", verb: "cancel", prompt: 3 });
    expect(signInAnswerCommand(hostKey, "")).toMatchObject({ verb: "answer_prompt", answer: "yes" });
    expect(signInAnswerCommand(hostKey, null)).toMatchObject({ answer: null });
  });

  it("says who asks", () => {
    expect(askedBy({ asker: "agent", environment: "main", terminal: 4 })).toBe("Asked by agent #4 (main)");
    expect(askedBy({ asker: "git" })).toBe("Asked by Krad ADE");
    expect(signInTitle({ asker: "host", destination: "me@devbox" })).toBe("Sign in to me@devbox");
  });
});
