import { useState } from "react";
import {
  countSeverities,
  fileCounts,
  filterBySeverity,
  scopeFiles,
  SEVERITY_LABELS,
  SEVERITY_ORDER,
  type ProblemEntry,
  type ProblemFile,
  type ProblemScope,
  type SeverityCounts,
  type SeverityFilter,
} from "../../state/problems";
import { FileIcon } from "../files/FileIcon";
import type { IconPaletteId } from "../files/fileIcons";
import { Icon } from "../primitives/Icon";
import { ProblemRow } from "./ProblemRow";

const PANEL_LABEL = "Problem list";
const FILTER_LABEL = "Filter problems by severity";
const SCOPE_LABEL = "Filter problems by scope";
const ALL_LABEL = "All";
const ALL_FILES_LABEL = "All files";
const CURRENT_FILE_LABEL = "Current file";
const NO_PROBLEMS_TITLE = "No problems found";
const NO_PROBLEMS_TEXT = "Diagnostics from your runtime appear here.";
const NO_MATCHES_TITLE = "No matching problems";
const NO_MATCHES_TEXT = "Try another severity or scope filter.";

const FILTERS: readonly { filter: SeverityFilter; label: string }[] = [
  { filter: "all", label: ALL_LABEL },
  { filter: "error", label: SEVERITY_LABELS.error },
  { filter: "warning", label: SEVERITY_LABELS.warning },
  { filter: "information", label: SEVERITY_LABELS.information },
  { filter: "hint", label: SEVERITY_LABELS.hint },
];

const SCOPES: readonly { scope: ProblemScope; label: string }[] = [
  { scope: "all", label: ALL_FILES_LABEL },
  { scope: "file", label: CURRENT_FILE_LABEL },
];

function severityCount(counts: SeverityCounts, filter: SeverityFilter): number {
  return filter === "all" ? counts.total : counts[filter];
}

export function ProblemsPanel({
  files,
  currentPath,
  palette,
  onOpen,
}: {
  files: readonly ProblemFile[];
  currentPath: string | undefined;
  palette: IconPaletteId;
  onOpen: (path: string, line: number) => void;
}) {
  const [severity, setSeverity] = useState<SeverityFilter>("all");
  const [scope, setScope] = useState<ProblemScope>("all");
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set());
  const scoped = scopeFiles(files, scope, currentPath);
  const counts = fileCounts(scoped);
  const shown = filterBySeverity(scoped, severity);

  function toggle(path: string) {
    setCollapsed((previous) => {
      const next = new Set(previous);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      return next;
    });
  }

  function jump(problem: ProblemEntry) {
    onOpen(problem.path, problem.line - 1);
  }

  function group(file: ProblemFile) {
    const open = !collapsed.has(file.path);
    const perFile = countSeverities(file.problems);
    return (
      <section key={file.path} className="problems-file">
        <button className="problems-file-head" aria-expanded={open} onClick={() => toggle(file.path)}>
          <Icon name={open ? "arrow-down-01" : "arrow-right-01"} size="xs" tone="muted" />
          <FileIcon name={file.name} palette={palette} />
          <span className="problems-file-name">{file.name}</span>
          <span className="problems-file-path">{file.relative}</span>
          {SEVERITY_ORDER.map((known) =>
            perFile[known] > 0 ? (
              <span key={known} className={`problems-file-count ${known}`}>
                {perFile[known]}
              </span>
            ) : null,
          )}
        </button>
        {open && file.problems.map((problem, index) => <ProblemRow key={index} problem={problem} onOpen={jump} />)}
      </section>
    );
  }

  return (
    <div className="problems-panel" role="region" aria-label={PANEL_LABEL}>
      <div className="problems-filters" role="group" aria-label={FILTER_LABEL}>
        {FILTERS.map((known) => (
          <button
            key={known.filter}
            className={`problems-filter ${known.filter}${known.filter === severity ? " active" : ""}`}
            aria-pressed={known.filter === severity}
            onClick={() => setSeverity(known.filter)}
          >
            {known.filter !== "all" && <span className={`problems-filter-dot ${known.filter}`} />}
            {known.label}
            <span className="problems-filter-count">{severityCount(counts, known.filter)}</span>
          </button>
        ))}
      </div>
      <div className="problems-scopes" role="group" aria-label={SCOPE_LABEL}>
        {SCOPES.map((known) => (
          <button
            key={known.scope}
            className={known.scope === scope ? "problems-scope active" : "problems-scope"}
            aria-pressed={known.scope === scope}
            disabled={known.scope === "file" && currentPath === undefined}
            onClick={() => setScope(known.scope)}
          >
            {known.label}
          </button>
        ))}
      </div>
      {shown.length === 0 ? (
        <div className="empty problems-empty">
          <Icon name="alert-circle" size="sm" tone="muted" />
          <strong>{files.length === 0 ? NO_PROBLEMS_TITLE : NO_MATCHES_TITLE}</strong>
          <span className="detail">{files.length === 0 ? NO_PROBLEMS_TEXT : NO_MATCHES_TEXT}</span>
        </div>
      ) : (
        <div className="problems-scroll">{shown.map(group)}</div>
      )}
    </div>
  );
}
