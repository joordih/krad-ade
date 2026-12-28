import { useEffect, useRef } from "react";
import { Mark, type MarkName } from "../marks";
import { entryLabels } from "./suggestions";
import type { Suggested, Suggestion } from "./useSuggestions";

const LOADING = "Searching…";
const NO_FILES = "No files match";
const NO_SKILLS = "No commands or skills match";

function labelsOf(row: Suggestion): { icon: MarkName; name: string; detail: string } {
  if (row.kind === "skill") return { icon: "slash", name: row.skill.name, detail: row.skill.description };
  const { name, folder } = entryLabels(row.entry.path);
  return { icon: row.entry.kind === "directory" ? "folder" : "file", name, detail: folder };
}

export function SuggestionMenu({ suggested, onPick, onHover }: { suggested: Suggested; onPick: (row: Suggestion) => void; onHover: (index: number) => void }) {
  const { rows, trigger, selected } = suggested;
  const empty = trigger.kind === "mention" ? NO_FILES : NO_SKILLS;
  const option = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    option.current?.scrollIntoView?.({ block: "nearest" });
  }, [rows, selected]);

  return (
    <div className="suggestions" role="listbox">
      {rows === undefined && <div className="suggestion-note">{LOADING}</div>}
      {rows?.length === 0 && <div className="suggestion-note">{empty}</div>}
      {rows?.map((row, index) => {
        const { icon, name, detail } = labelsOf(row);
        return (
          <button
            key={`${name}/${detail}`}
            ref={index === selected ? option : undefined}
            className={index === selected ? "suggestion selected" : "suggestion"}
            role="option"
            aria-selected={index === selected}
            onMouseDown={(event) => event.preventDefault()}
            onMouseEnter={() => onHover(index)}
            onClick={() => onPick(row)}
          >
            <Mark name={icon} />
            <span className="suggestion-name">{name}</span>
            <span className="suggestion-detail">{detail}</span>
          </button>
        );
      })}
    </div>
  );
}
