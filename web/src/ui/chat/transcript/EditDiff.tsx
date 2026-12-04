import type { FileEdit } from "../../../protocol/FileEdit";
import { baseName } from "../../files/treeRows";
import { lineNumber, numberedLines, shownEditLines, signOf } from "./diffs";

const GAP_MARK = "⋯";
const MORE_SUFFIX = "more lines";

export function EditDiff({ edit, showPath }: { edit: FileEdit; showPath: boolean }) {
  const { lines, hidden } = shownEditLines(edit.lines);
  const numbered = numberedLines(lines);
  return (
    <div className="tool-diff">
      {showPath && (
        <div className="edit-path" title={edit.path}>
          {baseName(edit.path)}
        </div>
      )}
      {lines.map((line, at) =>
        line.change === "Gap" ? (
          <div key={at} className="edit-line gap">
            <span className="edit-text">{GAP_MARK}</span>
          </div>
        ) : (
          <div key={at} className={`edit-line ${line.change.toLowerCase()}`}>
            {numbered && <span className="edit-number">{lineNumber(line) ?? ""}</span>}
            <span className="edit-sign">{signOf(line)}</span>
            <span className="edit-text">{line.text}</span>
          </div>
        ),
      )}
      {hidden > 0 && <div className="edit-more">{`… ${hidden} ${MORE_SUFFIX}`}</div>}
    </div>
  );
}
