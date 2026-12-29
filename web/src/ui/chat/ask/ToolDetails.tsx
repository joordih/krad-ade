import type { FileEdit } from "../../../protocol/FileEdit";
import { EditDiff } from "../transcript/EditDiff";

export function ToolDetails({ title = null, summary, edits }: { title?: string | null; summary: string; edits: readonly FileEdit[] }) {
  return (
    <div className="ask-box">
      {title && <div className="ask-box-title">{title}</div>}
      {summary && <pre>{summary}</pre>}
      {edits.map((edit, index) => (
        <EditDiff key={`${edit.path}-${index}`} edit={edit} showPath />
      ))}
    </div>
  );
}
