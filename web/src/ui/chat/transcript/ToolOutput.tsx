import type { ShownOutput } from "../../../protocol/ShownOutput";

export function ToolOutput({ output }: { output: ShownOutput }) {
  if (!output.text && !output.failure) return null;
  return (
    <div className="tool-output">
      {output.text && <div className="tool-output-text">{output.text}</div>}
      {output.failure && <div className="tool-output-failure">{output.failure}</div>}
    </div>
  );
}
