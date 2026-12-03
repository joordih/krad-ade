import type { VaultIndex } from "./notes";
import { noteName, resolveLink } from "./notes";

export const NOTE_GRAPH_HOPS = 2;
export const GRAPH_WIDTH = 1000;
export const GRAPH_HEIGHT = 640;

const REPULSION = 1800;
const SPRING = 0.02;
const SPRING_LENGTH = 70;
const CENTERING = 0.005;
const DAMPING = 0.85;
const MAX_SPEED = 40;
const START_RADIUS = 12;
const GOLDEN_ANGLE = 2.399963;
const MIN_DISTANCE = 1;
const STEPS = 140;
const PADDING = 90;
const NODE_MIN = 6;
const NODE_GROWTH = 1.5;
const NODE_MAX = 18;

export type NoteGraph = { nodes: string[]; edges: Array<[number, number]> };

export type GraphNode = { path: string; label: string; x: number; y: number; radius: number; degree: number };

export type GraphEdge = { from: number; to: number };

export type NoteGraphLayout = { nodes: GraphNode[]; edges: GraphEdge[]; width: number; height: number };

type Vector = { x: number; y: number };

function edgeKey(left: number, right: number): string {
  return left < right ? `${left}:${right}` : `${right}:${left}`;
}

export function noteGraph(index: VaultIndex): NoteGraph {
  const nodes = index.notes.map((note) => note.path);
  const positions = new Map(nodes.map((path, at) => [path, at]));
  const seen = new Set<string>();
  const edges: Array<[number, number]> = [];
  index.notes.forEach((note) => {
    const from = positions.get(note.path);
    if (from === undefined) return;
    for (const link of note.links) {
      const target = resolveLink(index, note.path, link);
      const to = target === undefined ? undefined : positions.get(target);
      if (to === undefined || to === from) continue;
      const key = edgeKey(from, to);
      if (seen.has(key)) continue;
      seen.add(key);
      edges.push(from < to ? [from, to] : [to, from]);
    }
  });
  edges.sort((left, right) => left[0] - right[0] || left[1] - right[1]);
  return { nodes, edges };
}

function adjacency(graph: NoteGraph): number[][] {
  const links = graph.nodes.map((): number[] => []);
  for (const [left, right] of graph.edges) {
    links[left]?.push(right);
    links[right]?.push(left);
  }
  return links;
}

export function graphAround(graph: NoteGraph, path: string, hops = NOTE_GRAPH_HOPS): NoteGraph {
  const start = graph.nodes.indexOf(path);
  if (start < 0) return { nodes: [], edges: [] };
  const links = adjacency(graph);
  const discovered = new Map<number, number>([[start, 0]]);
  const order = [start];
  const queue = [start];
  while (queue.length > 0) {
    const at = queue.shift();
    if (at === undefined) break;
    const depth = discovered.get(at) ?? 0;
    if (depth >= hops) continue;
    for (const next of links[at] ?? []) {
      if (discovered.has(next)) continue;
      discovered.set(next, depth + 1);
      order.push(next);
      queue.push(next);
    }
  }
  const remapped = new Map(order.map((node, at) => [node, at]));
  const edges: Array<[number, number]> = [];
  for (const [left, right] of graph.edges) {
    const from = remapped.get(left);
    const to = remapped.get(right);
    if (from === undefined || to === undefined) continue;
    edges.push([from, to]);
  }
  return { nodes: order.map((at) => graph.nodes[at] ?? ""), edges };
}

export function graphDegrees(graph: NoteGraph): number[] {
  return adjacency(graph).map((links) => links.length);
}

function seed(count: number): Vector[] {
  return Array.from({ length: count }, (_, at) => {
    const angle = at * GOLDEN_ANGLE;
    const radius = START_RADIUS * Math.sqrt(at + 1);
    return { x: Math.cos(angle) * radius, y: Math.sin(angle) * radius };
  });
}

function step(points: Vector[], velocities: Vector[], graph: NoteGraph): void {
  const forces = points.map((): Vector => ({ x: 0, y: 0 }));
  for (let left = 0; left < points.length; left += 1) {
    const a = points[left];
    const forceA = forces[left];
    if (!a || !forceA) continue;
    for (let right = left + 1; right < points.length; right += 1) {
      const b = points[right];
      const forceB = forces[right];
      if (!b || !forceB) continue;
      const dx = a.x - b.x;
      const dy = a.y - b.y;
      const distance = Math.max(MIN_DISTANCE, Math.hypot(dx, dy));
      const push = REPULSION / (distance * distance);
      forceA.x += (dx / distance) * push;
      forceA.y += (dy / distance) * push;
      forceB.x -= (dx / distance) * push;
      forceB.y -= (dy / distance) * push;
    }
    forceA.x -= a.x * CENTERING;
    forceA.y -= a.y * CENTERING;
  }
  for (const [left, right] of graph.edges) {
    const a = points[left];
    const b = points[right];
    const forceA = forces[left];
    const forceB = forces[right];
    if (!a || !b || !forceA || !forceB) continue;
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const distance = Math.max(MIN_DISTANCE, Math.hypot(dx, dy));
    const pull = (distance - SPRING_LENGTH) * SPRING;
    forceA.x += (dx / distance) * pull;
    forceA.y += (dy / distance) * pull;
    forceB.x -= (dx / distance) * pull;
    forceB.y -= (dy / distance) * pull;
  }
  points.forEach((point, at) => {
    const force = forces[at];
    const velocity = velocities[at];
    if (!force || !velocity) return;
    velocity.x = (velocity.x + force.x) * DAMPING;
    velocity.y = (velocity.y + force.y) * DAMPING;
    const speed = Math.hypot(velocity.x, velocity.y);
    if (speed > MAX_SPEED) {
      velocity.x = (velocity.x / speed) * MAX_SPEED;
      velocity.y = (velocity.y / speed) * MAX_SPEED;
    }
    point.x += velocity.x;
    point.y += velocity.y;
  });
}

export function layoutGraph(graph: NoteGraph, width = GRAPH_WIDTH, height = GRAPH_HEIGHT): NoteGraphLayout {
  const points = seed(graph.nodes.length);
  const velocities = graph.nodes.map((): Vector => ({ x: 0, y: 0 }));
  for (let at = 0; at < STEPS; at += 1) step(points, velocities, graph);
  const xs = points.map((point) => point.x);
  const ys = points.map((point) => point.y);
  const minX = xs.length > 0 ? Math.min(...xs) : 0;
  const maxX = xs.length > 0 ? Math.max(...xs) : 0;
  const minY = ys.length > 0 ? Math.min(...ys) : 0;
  const maxY = ys.length > 0 ? Math.max(...ys) : 0;
  const spanX = Math.max(MIN_DISTANCE, maxX - minX);
  const spanY = Math.max(MIN_DISTANCE, maxY - minY);
  const scale = Math.min((width - PADDING * 2) / spanX, (height - PADDING * 2) / spanY);
  const offsetX = (width - spanX * scale) / 2;
  const offsetY = (height - spanY * scale) / 2;
  const degrees = graphDegrees(graph);
  const nodes = points.map((point, at) => {
    const degree = degrees[at] ?? 0;
    return {
      path: graph.nodes[at] ?? "",
      label: noteName(graph.nodes[at] ?? ""),
      x: (point.x - minX) * scale + offsetX,
      y: (point.y - minY) * scale + offsetY,
      radius: Math.min(NODE_MAX, NODE_MIN + degree * NODE_GROWTH),
      degree,
    };
  });
  return {
    nodes,
    edges: graph.edges.map(([from, to]) => ({ from, to })),
    width,
    height,
  };
}
