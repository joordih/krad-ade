import { describe, expect, it } from "vitest";
import { badgeInitial, sessionTitle } from "./sessionTitle";

describe("the session header", () => {
  it("takes the badge from the first letter, whole even outside the basic plane", () => {
    expect(badgeInitial(" krad")).toBe("K");
    expect(badgeInitial("🚀 launch")).toBe("🚀");
    expect(badgeInitial("")).toBe("");
  });

  it("adds the branch of a cloud session to its title", () => {
    expect(sessionTitle({ name: "Fix login", cloud: null })).toBe("Fix login");
    expect(sessionTitle({ name: "Fix login", cloud: { runner: 1, repo_dir: "", worktree: "", branch: "krad/fix" } })).toBe(
      "Fix login · Cloud · krad/fix",
    );
  });
});
