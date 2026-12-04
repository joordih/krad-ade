import { describe, expect, it } from "vitest";
import { commitGraph, laneColor } from "./graph";

function commit(sha: string, parents: string[] = []) {
  return { sha, parents };
}

describe("commit graph", () => {
  it("draws a straight history in one lane", () => {
    const rows = commitGraph([commit("c", ["b"]), commit("b", ["a"]), commit("a")]);
    expect(rows.map((row) => [row.node, row.width])).toEqual([
      [0, 1],
      [0, 1],
      [0, 1],
    ]);
    expect(rows[1]?.above).toEqual([{ from: 0, to: 0, color: 0 }]);
    expect(rows[0]?.below).toEqual([{ from: 0, to: 0, color: 0 }]);
  });

  it("opens a second lane for a merge parent", () => {
    const rows = commitGraph([
      commit("m", ["b", "f"]),
      commit("f", ["a"]),
      commit("b", ["a"]),
      commit("a"),
    ]);
    expect(rows[0]?.below).toEqual([
      { from: 0, to: 0, color: 0 },
      { from: 0, to: 1, color: 1 },
    ]);
    expect(rows[1]?.node).toBe(1);
    expect(rows[1]?.color).toBe(1);
    expect(rows[2]?.node).toBe(0);
    expect(rows[2]?.below).toEqual([
      { from: 0, to: 0, color: 0 },
      { from: 1, to: 1, color: 1 },
    ]);
    expect(rows[3]?.above).toEqual([
      { from: 0, to: 0, color: 0 },
      { from: 1, to: 0, color: 1 },
    ]);
    expect(rows[3]?.width).toBe(2);
  });

  it("puts a branch tip without children in a free lane", () => {
    const rows = commitGraph([commit("x", ["a"]), commit("y", ["a"]), commit("a")]);
    expect(rows[1]?.node).toBe(1);
    expect(rows[1]?.above).toEqual([{ from: 0, to: 0, color: 0 }]);
    expect(rows[2]?.above).toEqual([
      { from: 0, to: 0, color: 0 },
      { from: 1, to: 0, color: 1 },
    ]);
  });

  it("cycles the seven lane colours", () => {
    expect(laneColor(0)).toBe(0);
    expect(laneColor(7)).toBe(0);
    expect(laneColor(8)).toBe(1);
  });
});
