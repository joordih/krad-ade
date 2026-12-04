import { useMemo, useState } from "react";
import type { KraddieActivity } from "../../protocol/KraddieActivity";
import {
  buildHeatmap,
  HEAT_METRICS,
  heatMetricLabel,
  type HeatCell,
  type HeatMetric,
} from "../../state/kraddieHeatmap";
import { Select } from "../primitives/Select";

const TITLE = "Activity";
const RANGE = "over six months";
const WEEKDAYS = ["Mon", "", "Wed", "", "Fri", "", ""];

export function KraddieHeatmap({ activity, now }: { activity: KraddieActivity; now: Date }) {
  const [metric, setMetric] = useState<HeatMetric>("runs");
  const map = useMemo(() => buildHeatmap(activity, now, metric), [activity, now, metric]);
  return (
    <div className="kraddie-heatmap">
      <header className="kraddie-section-head">
        <h3>{TITLE}</h3>
        <label className="kraddie-heatmap-metric">
          <span className="visually-hidden">Heatmap metric</span>
          <Select value={metric} onChange={(event) => setMetric(event.target.value as HeatMetric)}>
            {HEAT_METRICS.map((known) => (
              <option value={known.id} key={known.id}>
                {known.label}
              </option>
            ))}
          </Select>
        </label>
      </header>
      <div className="kraddie-heatmap-body" role="img" aria-label={`${heatMetricLabel(metric)} ${RANGE}: ${map.total}`}>
        <div className="kraddie-heatmap-days" aria-hidden="true">
          {WEEKDAYS.map((label, at) => (
            <span key={at}>{label}</span>
          ))}
        </div>
        <div className="kraddie-heatmap-weeks">
          <div
            className="kraddie-heatmap-months"
            style={{ gridTemplateColumns: `repeat(${map.weeks.length}, minmax(0, 1fr))` }}
          >
            {map.months.map((month) => (
              <span key={`${month.label}-${month.week}`} style={{ gridColumnStart: month.week + 1 }}>
                {month.label}
              </span>
            ))}
          </div>
          <div className="kraddie-heatmap-grid">
            {map.weeks.map((week, index) => (
              <div className="kraddie-heatmap-week" key={index}>
                {week.map((cell, day) => (
                  <span
                    className={cell ? `kraddie-heat level-${cell.level}` : "kraddie-heat empty"}
                    key={day}
                    title={cell ? cellTitle(cell, metric) : undefined}
                  />
                ))}
              </div>
            ))}
          </div>
        </div>
      </div>
      <footer className="kraddie-heatmap-foot">
        <span>
          <strong>{map.total}</strong> {RANGE}
        </span>
        <span className="kraddie-heatmap-legend" aria-hidden="true">
          Less
          {[0, 1, 2, 3, 4].map((level) => (
            <i className={`kraddie-heat level-${level}`} key={level} />
          ))}
          More
        </span>
      </footer>
    </div>
  );
}

function cellTitle(cell: HeatCell, metric: HeatMetric): string {
  const [year, month, day] = cell.date.split("-").map(Number);
  const date = new Date(year ?? 2000, (month ?? 1) - 1, day ?? 1);
  const when = date.toLocaleDateString("en", { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  return `${cell.value} ${heatMetricLabel(metric).toLowerCase()} on ${when}`;
}
