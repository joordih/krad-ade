import { describe, expect, it } from "vitest";
import {
  RUNTIME_REACH,
  answerCloudPatchCommand,
  bringCloudHomeCommand,
  checkRunnerLoginsCommand,
  createCloudSessionCommand,
  ensureRunnerCommand,
  forgetClaudeTokenCommand,
  hostCloudSessionCommand,
  keepClaudeTokenCommand,
  openClaudeSetupCommand,
  openCloudRequestCommand,
  openRunnerSignInCommand,
  pushCloudBranchCommand,
  reconnectRunnerCommand,
  removeRunnerCommand,
  sendToCloudCommand,
} from "./cloud";

const terminal = { environment: "main", terminal: 9 };

describe("cloud commands", () => {
  it("creates a runtime-reached cloud session", () => {
    expect(createCloudSessionCommand("main", 2, 3)).toEqual({
      area: "cloud",
      verb: "create",
      environment: "main",
      group: 2,
      runner: 3,
      reach: RUNTIME_REACH,
      first: null,
    });
  });

  it("sends a session and answers a patch", () => {
    expect(sendToCloudCommand("main", 4, 3)).toEqual({
      area: "cloud",
      verb: "send",
      environment: "main",
      session: 4,
      runner: 3,
      prompt: null,
    });
    expect(answerCloudPatchCommand(7, "bring")).toEqual({ area: "cloud", verb: "answer_patch", draft: 7, answer: "bring" });
  });

  it("hosts and moves a cloud session", () => {
    const hosted = { name: "App", workspace: {} };
    expect(hostCloudSessionCommand(hosted as never).verb).toBe("host");
    expect(pushCloudBranchCommand("main", 4).verb).toBe("push");
    expect(openCloudRequestCommand("main", 4).verb).toBe("open_request");
    expect(bringCloudHomeCommand("main", 4).verb).toBe("bring_home");
  });
});

describe("runner commands", () => {
  it("builds the lifecycle commands", () => {
    expect(ensureRunnerCommand(3)).toEqual({ area: "runner", verb: "ensure", runner: 3 });
    expect(reconnectRunnerCommand(3)).toEqual({ area: "runner", verb: "reconnect", runner: 3 });
    expect(removeRunnerCommand(3)).toEqual({ area: "runner", verb: "remove", runner: 3 });
    expect(checkRunnerLoginsCommand(3)).toEqual({ area: "runner", verb: "check_logins", runner: 3 });
  });

  it("keeps only a valid trimmed Claude token", () => {
    expect(keepClaudeTokenCommand(3, " sk-ant-one ")).toEqual({ area: "runner", verb: "keep_claude_token", runner: 3, token: "sk-ant-one" });
    expect(keepClaudeTokenCommand(3, "two words")).toBeUndefined();
    expect(forgetClaudeTokenCommand(3)).toEqual({ area: "runner", verb: "forget_claude_token", runner: 3 });
  });

  it("opens sign-in and token setup in a helper terminal", () => {
    expect(openRunnerSignInCommand(terminal, 3, "github")).toEqual({
      area: "runner",
      verb: "open_sign_in",
      terminal,
      runner: 3,
      cli: "github",
    });
    expect(openClaudeSetupCommand(terminal)).toEqual({ area: "runner", verb: "open_claude_setup", terminal });
  });
});
