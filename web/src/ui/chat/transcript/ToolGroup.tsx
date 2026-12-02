import { useState } from "react";
import type { ChatMessage } from "../../../protocol/ChatMessage";
import type { ShownOutput } from "../../../protocol/ShownOutput";
import type { ToolCall } from "../../../protocol/ToolCall";
import { baseName } from "../../files/treeRows";
import { Icon } from "../../primitives/Icon";
import { editCounts, hasToolDetails, toolFailed } from "./diffs";
import { EditDiff } from "./EditDiff";
import { ToolOutput } from "./ToolOutput";
import { doingLabel, doneSummary, lookOf, namesFile, oneLine, rowVerb, toolIcon } from "./tools";

function CallRow({ call, output }: { call: ToolCall; output: ShownOutput | undefined }) {
  const [opened, setOpened] = useState<boolean>();
  const look = lookOf(call);
  const counts = editCounts(call.edits);
  const failure = toolFailed(output);
  const details = hasToolDetails(call, output);
  const open = opened ?? failure !== null;
  const row = (
    <>
      <span className="tool-verb">{rowVerb(call)}</span>
      {namesFile(look) && call.summary ? (
        <span className="file-chip" title={call.summary}>
          <Icon name="file-01" size="xs" tone="muted" />
          {baseName(call.summary)}
        </span>
      ) : (
        <span className="tool-target">{oneLine(call.summary)}</span>
      )}
      {counts && <span className="tool-counts">{counts}</span>}
      {failure && <Icon name="alert-circle" size="xs" tone="warning" />}
      {details && <Icon name={open ? "arrow-up-01" : "arrow-down-01"} size="xs" tone="subtle" />}
    </>
  );
  return (
    <div className={failure ? "tool-call failed" : "tool-call"}>
      <span className="tool-rail" aria-hidden="true" />
      {details ? (
        <button className="tool-call-head" aria-expanded={open} onClick={() => setOpened(!open)}>
          {row}
        </button>
      ) : (
        <div className="tool-call-head">{row}</div>
      )}
      {details && open && (
        <div className="tool-detail">
          {(call.edits ?? []).map((edit, index) => (
            <EditDiff key={`${edit.path}-${index}`} edit={edit} showPath={(call.edits?.length ?? 0) > 1} />
          ))}
          {output && <ToolOutput output={output} />}
        </div>
      )}
    </div>
  );
}

export function ToolGroup({
  calls,
  outputs,
  running,
  hidden,
}: {
  calls: ToolCall[];
  outputs: ChatMessage["tool_outputs"];
  running: boolean;
  hidden?: ReadonlySet<string>;
}) {
  const [opened, setOpened] = useState<boolean>();
  const open = opened ?? running;
  const shown = hidden ? calls.filter((call) => call.id == null || !hidden.has(call.id)) : calls;
  const last = shown.at(-1);
  const look = last ? lookOf(last) : "other";
  return (
    <div className="tool-group">
      <button className={running ? "tool-head running" : "tool-head"} aria-expanded={open} onClick={() => setOpened(!open)}>
        <Icon name={toolIcon(look)} size="sm" tone="muted" />
        <span className="tool-label">{running ? doingLabel(look) : doneSummary(shown)}</span>
        <Icon name={open ? "arrow-up-01" : "arrow-down-01"} size="sm" tone="muted" />
      </button>
      {open && (
        <div className="tool-calls">
          {shown.map((call, index) => (
            <CallRow key={call.id ?? index} call={call} output={call.id ? outputs[call.id] : undefined} />
          ))}
        </div>
      )}
    </div>
  );
}
