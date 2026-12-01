import { laneColor, type GraphRow, type Segment } from "../../state/graph";

const LANE = 14;
const HEIGHT = 24;
const CENTER = HEIGHT / 2;
const LANE_CENTER = LANE / 2;
const NODE_RADIUS = 4;
const STROKE = 1.5;

function x(lane: number): number {
  return lane * LANE + LANE_CENTER;
}

function path(segment: Segment, fromY: number, toY: number): string {
  const start = x(segment.from);
  const end = x(segment.to);
  if (start === end) return `M ${start} ${fromY} L ${end} ${toY}`;
  const middle = (fromY + toY) / 2;
  return `M ${start} ${fromY} C ${start} ${middle} ${end} ${middle} ${end} ${toY}`;
}

export function HistoryGraph({ row }: { row: GraphRow | undefined }) {
  if (!row) return <span className="history-graph" aria-hidden="true" />;
  const width = row.width * LANE;
  return (
    <span className="history-graph" aria-hidden="true">
      <svg width={width} height={HEIGHT} viewBox={`0 0 ${width} ${HEIGHT}`} role="presentation">
        {row.above.map((segment, at) => (
          <path
            key={`above-${at}`}
            className={`history-lane lane-${laneColor(segment.color)}`}
            d={path(segment, 0, CENTER)}
            fill="none"
            strokeWidth={STROKE}
          />
        ))}
        {row.below.map((segment, at) => (
          <path
            key={`below-${at}`}
            className={`history-lane lane-${laneColor(segment.color)}`}
            d={path(segment, CENTER, HEIGHT)}
            fill="none"
            strokeWidth={STROKE}
          />
        ))}
        <circle
          className={`history-node lane-${laneColor(row.color)}`}
          cx={x(row.node)}
          cy={CENTER}
          r={NODE_RADIUS}
        />
      </svg>
    </span>
  );
}
