import type { DiagnosticSeverity } from "../../protocol/DiagnosticSeverity";
import type { ProblemEntry } from "../../state/problems";
import { Icon, type IconTone } from "../primitives/Icon";

const SEVERITY_ICONS: Record<DiagnosticSeverity, string> = {
  error: "cancel-circle",
  warning: "flag-02",
  information: "information-circle",
  hint: "comment-01",
};

const SEVERITY_TONES: Record<DiagnosticSeverity, IconTone> = {
  error: "error",
  warning: "warning",
  information: "accent",
  hint: "muted",
};

export function ProblemRow({ problem, onOpen }: { problem: ProblemEntry; onOpen: (problem: ProblemEntry) => void }) {
  return (
    <button
      className="problems-problem"
      title={`${problem.path}:${problem.line}:${problem.column}`}
      onClick={() => onOpen(problem)}
    >
      <Icon name={SEVERITY_ICONS[problem.severity]} size="sm" tone={SEVERITY_TONES[problem.severity]} />
      <span className="problems-problem-message">{problem.message}</span>
      <span className="problems-problem-place">
        {problem.line}:{problem.column}
      </span>
      {problem.source && <span className="problems-problem-source">{problem.source}</span>}
    </button>
  );
}
