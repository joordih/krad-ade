import type { CodeDiagnostic } from "../../protocol/CodeDiagnostic";
import type { DiagnosticSeverity } from "../../protocol/DiagnosticSeverity";

export const MINIMAP_MAX_COLUMNS = 120;
export const MINIMAP_MAX_ROWS = 240;

export type MinimapRow = {
  width: number;
  severity?: DiagnosticSeverity;
};

const SEVERITY_RANK: Record<DiagnosticSeverity, number> = { error: 3, warning: 2, information: 1, hint: 0 };
const FULL_PERCENT = 100;

function worse(left: DiagnosticSeverity, right: DiagnosticSeverity | undefined): boolean {
  return right === undefined || SEVERITY_RANK[left] > SEVERITY_RANK[right];
}

function severityByLine(diagnostics: readonly CodeDiagnostic[]): Map<number, DiagnosticSeverity> {
  const lines = new Map<number, DiagnosticSeverity>();
  for (const diagnostic of diagnostics) {
    const line = diagnostic.range.start.line;
    if (worse(diagnostic.severity, lines.get(line))) lines.set(line, diagnostic.severity);
  }
  return lines;
}

export function minimapRows(
  lines: readonly string[],
  diagnostics: readonly CodeDiagnostic[],
  maxRows = MINIMAP_MAX_ROWS,
): MinimapRow[] {
  if (lines.length === 0) return [];
  const severity = severityByLine(diagnostics);
  const group = Math.max(1, Math.ceil(lines.length / Math.max(maxRows, 1)));
  const rows: MinimapRow[] = [];
  for (let start = 0; start < lines.length; start += group) {
    let columns = 0;
    let worst: DiagnosticSeverity | undefined;
    for (let line = start; line < Math.min(start + group, lines.length); line += 1) {
      columns = Math.max(columns, (lines[line] ?? "").trimEnd().length);
      const known = severity.get(line);
      if (known && worse(known, worst)) worst = known;
    }
    rows.push({ width: Math.min(columns, MINIMAP_MAX_COLUMNS) / MINIMAP_MAX_COLUMNS, severity: worst });
  }
  return rows;
}

export function minimapFraction(clientY: number, top: number, height: number): number {
  if (height <= 0) return 0;
  return Math.max(0, Math.min(1, (clientY - top) / height));
}

export function minimapScrollTop(fraction: number, scrollHeight: number, clientHeight: number): number {
  return Math.max(0, Math.min(1, fraction)) * Math.max(0, scrollHeight - clientHeight);
}

export function minimapWidth(row: MinimapRow): string {
  return `${Math.max(row.width, 0) * FULL_PERCENT}%`;
}
