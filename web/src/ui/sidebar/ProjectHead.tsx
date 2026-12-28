import type { ReactNode } from "react";
import type { AttentionKind } from "../../protocol/AttentionKind";
import { Glyph } from "../primitives/Glyph";
import { noticeDot } from "./sessionDetail";

export function ProjectHead({
  name,
  folded,
  count,
  notice,
  onToggle,
  children,
}: {
  name: string;
  folded: boolean;
  count: number;
  notice: AttentionKind | undefined;
  onToggle: () => void;
  children?: ReactNode;
}) {
  const dot = folded ? noticeDot(notice) : undefined;
  return (
    <div className="project-head">
      <button className="project-fold" type="button" aria-expanded={!folded} onClick={onToggle}>
        <span className={folded ? "project-chevron" : "project-chevron open"}>
          <Glyph name="chevron-right" size="xs" />
        </span>
        <span className="project-name">{name}</span>
        {folded && <span className="project-count">{count}</span>}
        {dot && <span className={`notice-dot ${dot.tone}`} role="img" aria-label={dot.label} />}
      </button>
      {children}
    </div>
  );
}
