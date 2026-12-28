import { describe, expect, it } from "vitest";
import type { AcpPermissionOption } from "../../../protocol/AcpPermissionOption";
import { acpOptions, askTitle, isOtherLabel, linkHost, rejects, toolTitle } from "./askWording";

function option(id: string, kind: AcpPermissionOption["kind"]): AcpPermissionOption {
  return { id, name: id, kind };
}

describe("ask wording", () => {
  it("tells the host of a link and none for one the browser cannot read", () => {
    expect(linkHost("https://login.example.test/connect?token=abc")).toBe("login.example.test");
    expect(linkHost("https://example.test:+443/")).toBeUndefined();
  });

  it("tells what each tool wants to do, like the desktop", () => {
    expect(toolTitle("Bash", "Shell", "ls")).toBe("Bash wants to run a command");
    expect(toolTitle("Edit", "Edit", "bus", "src/bus.rs")).toBe("Edit wants to edit src/bus.rs");
    expect(toolTitle("Edit", "Edit", "")).toBe("Edit wants to edit a file");
    expect(toolTitle("Read", "Read", "src/bus.rs")).toBe("Read wants to read src/bus.rs");
    expect(toolTitle("Grep", "Search", "bus")).toBe("Grep wants to search");
    expect(toolTitle("WebFetch", "Fetch", "")).toBe("WebFetch wants to fetch a URL");
    expect(toolTitle("Task", "Subagent", "")).toBe("Task wants to launch a subagent");
    expect(toolTitle("mcp__linear__create", "Other", "")).toBe("mcp__linear__create wants permission");
  });

  it("titles questions, plans and links", () => {
    expect(askTitle({ questions: [] })).toBe("Needs your input");
    expect(askTitle({ plan: { plan: "1. Do it" } })).toBe("Ready to review the plan");
    expect(askTitle({ url: { agent: "Kimi", message: "", url: "https://example.test" } })).toBe("Kimi wants to open a link");
  });

  it("offers the agent's options once each, allowing first", () => {
    const options = [option("never", "reject_always"), option("no", "reject_once"), option("always", "allow_always"), option("yes", "allow_once"), option("yes", "allow_once")];
    expect(acpOptions(options, true).map((entry) => entry.id)).toEqual(["yes", "always", "no", "never"]);
    expect(acpOptions(options, false).map((entry) => entry.id)).toEqual(["yes", "no", "never"]);
    expect(acpOptions([{ ...option("go", "allow_once"), name: " " }], true)[0]?.name).toBe("go");
    expect(options.filter(rejects)).toHaveLength(2);
  });

  it("recognises the own-answer row however it is punctuated", () => {
    expect(isOtherLabel("Other")).toBe(true);
    expect(isOtherLabel(" other... ")).toBe(true);
    expect(isOtherLabel("Other…")).toBe(true);
    expect(isOtherLabel("Others first")).toBe(false);
  });
});
