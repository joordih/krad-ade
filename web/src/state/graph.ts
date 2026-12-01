export const LANE_COLORS = 7;

export type Lane = number;
export type LaneColor = number;
export type Segment = { from: Lane; to: Lane; color: LaneColor };
export type GraphRow = {
  node: Lane;
  color: LaneColor;
  above: Segment[];
  below: Segment[];
  width: number;
};

type Track = { expects: string; color: LaneColor };
type Lanes = (Track | null)[];

function firstFree(lanes: Lanes): Lane {
  const free = lanes.findIndex((track) => track === null);
  if (free >= 0) return free;
  lanes.push(null);
  return lanes.length - 1;
}

function expecting(lanes: Lanes, sha: string): Lane | undefined {
  const lane = lanes.findIndex((track) => track?.expects === sha);
  return lane < 0 ? undefined : lane;
}

function trim(lanes: Lanes): void {
  while (lanes.length > 0 && lanes[lanes.length - 1] === null) lanes.pop();
}

export function commitGraph(commits: readonly { sha: string; parents: readonly string[] }[]): GraphRow[] {
  const lanes: Lanes = [];
  let nextColor = 0;
  return commits.map((commit) => {
    const expected = expecting(lanes, commit.sha);
    const node = expected ?? firstFree(lanes);
    const color = lanes[node]?.color ?? nextColor++;
    const above: Segment[] = [];
    lanes.forEach((track, lane) => {
      if (!track) return;
      if (track.expects === commit.sha) {
        above.push({ from: lane, to: node, color: track.color });
        lanes[lane] = null;
      } else {
        above.push({ from: lane, to: lane, color: track.color });
      }
    });
    const claimed = new Set<Lane>([node]);
    const below: Segment[] = [];
    const [first, ...rest] = commit.parents;
    if (first !== undefined) {
      lanes[node] = { expects: first, color };
      below.push({ from: node, to: node, color });
    } else {
      lanes[node] = null;
    }
    for (const parent of rest) {
      const known = expecting(lanes, parent);
      const lane = known ?? firstFree(lanes);
      if (known === undefined) lanes[lane] = { expects: parent, color: nextColor++ };
      claimed.add(lane);
      below.push({ from: node, to: lane, color: lanes[lane]!.color });
    }
    lanes.forEach((track, lane) => {
      if (track && !claimed.has(lane)) below.push({ from: lane, to: lane, color: track.color });
    });
    const width = Math.max(lanes.length, node + 1);
    trim(lanes);
    return { node, color, above, below, width };
  });
}

export function laneColor(color: LaneColor): number {
  return color % LANE_COLORS;
}
