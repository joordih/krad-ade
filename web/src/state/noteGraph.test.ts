import { describe, expect, it } from "vitest";
import { buildVaultIndex } from "./notes";
import { graphAround, graphDegrees, layoutGraph, noteGraph } from "./noteGraph";

const index = buildVaultIndex([
  { path: "A.md", text: "# A\n[[B]] [[C]]\n" },
  { path: "B.md", text: "# B\n[[A]] [[D]]\n" },
  { path: "C.md", text: "# C\n[[A]]\n" },
  { path: "D.md", text: "# D\n[[B]]\n" },
  { path: "E.md", text: "# E\n" },
]);

describe("note graph", () => {
  it("builds unique undirected edges between notes", () => {
    const graph = noteGraph(index);
    expect(graph.nodes).toEqual(["A.md", "B.md", "C.md", "D.md", "E.md"]);
    expect(graph.edges).toEqual([
      [0, 1],
      [0, 2],
      [1, 3],
    ]);
    expect(graphDegrees(graph)).toEqual([2, 2, 1, 1, 0]);
  });

  it("keeps the notes within the requested number of hops", () => {
    const graph = noteGraph(index);
    expect(graphAround(graph, "A.md", 1).nodes).toEqual(["A.md", "B.md", "C.md"]);
    expect(graphAround(graph, "A.md", 2).nodes).toEqual(["A.md", "B.md", "C.md", "D.md"]);
    expect(graphAround(graph, "A.md", 1).edges).toEqual([
      [0, 1],
      [0, 2],
    ]);
    expect(graphAround(graph, "missing.md")).toEqual({ nodes: [], edges: [] });
  });

  it("lays out every node inside the viewport deterministically", () => {
    const graph = noteGraph(index);
    const first = layoutGraph(graph);
    const second = layoutGraph(graph);
    expect(first).toEqual(second);
    expect(first.nodes).toHaveLength(5);
    for (const node of first.nodes) {
      expect(node.x).toBeGreaterThanOrEqual(0);
      expect(node.y).toBeGreaterThanOrEqual(0);
      expect(node.x).toBeLessThanOrEqual(first.width);
      expect(node.y).toBeLessThanOrEqual(first.height);
      expect(node.radius).toBeGreaterThanOrEqual(6);
      expect(node.radius).toBeLessThanOrEqual(18);
    }
    expect(first.nodes[0]?.label).toBe("A");
  });
});
