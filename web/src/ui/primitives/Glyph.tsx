import { GLYPHS, type GlyphName } from "./glyphs";
import type { IconSize } from "./Icon";

export type { GlyphName } from "./glyphs";

const GRID = "0 0 16 16";

export function Glyph({ name, size = "sm" }: { name: GlyphName; size?: IconSize }) {
  return (
    <span className={`icon glyph ${size}`} aria-hidden="true">
      <svg viewBox={GRID}>
        {GLYPHS[name].map((path) => (
          <path key={path} d={path} />
        ))}
      </svg>
    </span>
  );
}
