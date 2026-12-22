import { describe, expect, it } from "vitest";
import type { AcpPermissionOption } from "../../../protocol/AcpPermissionOption";
import { isOtherLabel, linkHost, sortAcpOptions, toolQuestion } from "./askWording";

function option(id: string, kind: AcpPermissionOption["kind"]): AcpPermissionOption {
  return { id, name: id, kind };
}

describe("ask wording", () => {
  it("tells the host of a link and none for one the browser cannot read", () => {
    expect(linkHost("https://login.example.test/connect?token=abc")).toBe("login.example.test");
    expect(linkHost("https://example.test:+443/")).toBeUndefined();
  });

  it("names the tool a permission asks about", () => {
    expect(toolQuestion("Bash", "Shell")).toBe("Allow this command?");
    expect(toolQuestion("Read", "Read")).toBe("Allow reading this file?");
    expect(toolQuestion("Write", "Edit")).toBe("Allow this edit?");
    expect(toolQuestion("Grep", "Search")).toBe("Allow this search?");
    expect(toolQuestion("Task", "Subagent")).toBe("Allow this subagent?");
    expect(toolQuestion("Plan", "Plan")).toBe("Allow this plan update?");
    expect(toolQuestion("Fetch", "Fetch")).toBe("Allow this request?");
    expect(toolQuestion("TodoWrite", "Checklist")).toBe("Allow this plan update?");
    expect(toolQuestion("AskUserQuestion", "Question")).toBe("Allow AskUserQuestion?");
    expect(toolQuestion("mcp__linear__create", "Other")).toBe("Allow mcp__linear__create?");
  });

  it("orders ACP options allowing first", () => {
    const sorted = sortAcpOptions([option("never", "reject_always"), option("no", "reject_once"), option("always", "allow_always"), option("yes", "allow_once")]);
    expect(sorted.map((entry) => entry.id)).toEqual(["yes", "always", "no", "never"]);
  });

  it("recognises the own-answer row however it is punctuated", () => {
    expect(isOtherLabel("Other")).toBe(true);
    expect(isOtherLabel(" other... ")).toBe(true);
    expect(isOtherLabel("Other…")).toBe(true);
    expect(isOtherLabel("Others first")).toBe(false);
  });
});
