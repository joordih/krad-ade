import { describe, expect, it } from "vitest";
import type { EnvironmentData } from "../protocol/EnvironmentData";
import { applyChange } from "./environments";

const environment: EnvironmentData = {
  name: "krad",
  nodes: [],
  meta: {},
  next_id: 1,
  title: null,
  groups: [],
};

describe("applyChange", () => {
  it("replaces the archive snapshot on an archive event", () => {
    const changed = applyChange(environment, { change: "archive", archive: { sessions: [], chats: [] } });
    expect(changed.archive).toEqual({ sessions: [], chats: [] });
    expect(changed.name).toBe(environment.name);
  });
});
