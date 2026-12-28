import { describe, expect, it } from "vitest";
import { workspaceEntries } from "./workspaces";

describe("the workspace picker", () => {
  it("names only the host of environments on another machine", () => {
    const entries = workspaceEntries(
      [{ name: "mac" }, { name: "here", host: { kind: "local" } }, { name: "vps", host: { kind: "ssh", destination: "dev@box" } }],
      [],
    );
    expect(entries).toEqual([
      { name: "mac", remote: false, detail: undefined, offline: false },
      { name: "here", remote: false, detail: undefined, offline: false },
      { name: "vps", remote: true, detail: "dev@box", offline: false },
    ]);
  });

  it("says when a host is away instead of naming it", () => {
    const vps = [{ name: "vps", host: { kind: "ssh", destination: "dev@box" } as const }];
    expect(workspaceEntries(vps, [{ environment: "vps", state: { state: "disconnected" } }])[0]).toMatchObject({
      detail: "Offline",
      offline: true,
    });
    expect(workspaceEntries(vps, [{ environment: "vps", state: { state: "reconnecting", attempt: 2 } }])[0]).toMatchObject({
      detail: "Connecting…",
      offline: false,
    });
  });
});
