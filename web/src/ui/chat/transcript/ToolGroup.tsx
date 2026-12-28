import { useEffect, useRef, useState } from "react";
import type { ChatMessage } from "../../../protocol/ChatMessage";
import type { ShownOutput } from "../../../protocol/ShownOutput";
import type { ToolCall } from "../../../protocol/ToolCall";
import { Mark } from "../marks";
import { editCounts, hasToolDetails, toolFailed } from "./diffs";
import { EditDiff } from "./EditDiff";
import { groupSummary, toolTarget, toolVerb } from "./tools";
import { ToolOutput } from "./ToolOutput";

const FAILED = "Error";

function CallRow({ call, output, single, focused }: { call: ToolCall; output: ShownOutput | undefined; single: boolean; focused: boolean }) {
  const [opened, setOpened] = useState(single);
  const row = useRef<HTMLDivElement>(null);
  const counts = editCounts(call.edits);
  const failed = toolFailed(output) !== null;
  const details = hasToolDetails(call, output);
  const open = focused || opened;
  const target = toolTarget(call);

  useEffect(() => {
    if (focused) row.current?.scrollIntoView({ block: "center" });
  }, [focused]);

  const content = (
    <>
      <span className="tool-verb">{toolVerb(call)}</span>
      {target && (
        <span className="tool-target" title={call.summary || target}>
          {target}
        </span>
      )}
      {failed && <span className="tool-failed">{FAILED}</span>}
      {!failed && counts.added > 0 && <span className="tool-count added">{`+${counts.added}`}</span>}
      {!failed && counts.removed > 0 && <span className="tool-count removed">{`−${counts.removed}`}</span>}
    </>
  );
  return (
    <div className={focused ? "tool-call search-active" : "tool-call"} ref={row}>
      {details ? (
        <button className="tool-call-head" aria-expanded={open} onClick={() => setOpened(!open)}>
          {content}
        </button>
      ) : (
        <div className="tool-call-head">{content}</div>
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
  hidden,
  focusCall,
}: {
  calls: ToolCall[];
  outputs: ChatMessage["tool_outputs"];
  hidden?: ReadonlySet<string>;
  focusCall?: string;
}) {
  const [opened, setOpened] = useState(false);
  const shown = hidden ? calls.filter((call) => call.id == null || !hidden.has(call.id)) : calls;
  const open = opened || (focusCall != null && shown.some((call) => call.id === focusCall));
  return (
    <div className="tool-group">
      <button className="fold-head" aria-expanded={open} onClick={() => setOpened(!open)}>
        <span className="fold-label">{groupSummary(shown)}</span>
        <Mark name="chevron-right" />
      </button>
      {open && (
        <div className="fold">
          <div className="tool-calls">
            {shown.map((call, index) => (
              <CallRow
                key={call.id ?? index}
                call={call}
                output={call.id ? outputs[call.id] : undefined}
                single={shown.length === 1}
                focused={call.id != null && call.id === focusCall}
              />
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
