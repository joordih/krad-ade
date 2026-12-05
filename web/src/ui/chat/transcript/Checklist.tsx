import { useState } from "react";
import type { Checklist as ChecklistData } from "../../../protocol/Checklist";
import type { ChecklistItem } from "../../../protocol/ChecklistItem";
import { Icon } from "../../primitives/Icon";
import { checklistFinished, checklistRows, collapses, doneCount } from "./checklists";

const TITLE = "Checklist";
const SHOW_ALL = "Show all";
const SHOW_LESS = "Show less";

const ICON: Record<ChecklistItem["status"], string> = {
  done: "checkmark-circle-02",
  in_progress: "loading-03",
  pending: "radio-button",
};

const LABEL: Record<ChecklistItem["status"], string> = {
  done: "Done",
  in_progress: "In progress",
  pending: "Pending",
};

export function Checklist({ checklist }: { checklist: ChecklistData }) {
  const [expanded, setExpanded] = useState(false);
  if (checklist.items.length === 0) return null;
  const done = doneCount(checklist);
  const rows = checklistRows(checklist, expanded);
  const finished = checklistFinished(checklist);
  return (
    <div className={finished ? "checklist done" : "checklist"}>
      <div className="checklist-head">
        <Icon name="task-done-01" size="sm" tone={finished ? "accent" : "muted"} />
        <span className="checklist-title">{TITLE}</span>
        <span className="checklist-count">
          {done}/{checklist.items.length}
        </span>
        {collapses(checklist) && (
          <button className="checklist-toggle" onClick={() => setExpanded(!expanded)}>
            {expanded ? SHOW_LESS : SHOW_ALL}
          </button>
        )}
      </div>
      <ul className="checklist-rows">
        {rows.map((item, index) => (
          <li key={`${item.text}-${index}`} className={`checklist-row ${item.status}`}>
            <Icon
              name={ICON[item.status]}
              size="sm"
              tone={item.status === "in_progress" ? "accent" : "muted"}
              spins={item.status === "in_progress"}
            />
            <span className="checklist-text">{item.text}</span>
            <span className="visually-hidden">{LABEL[item.status]}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
