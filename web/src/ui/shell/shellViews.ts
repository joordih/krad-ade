import type { ShortcutAction } from "../../state/keymap";
import type { GlyphName } from "../primitives/glyphs";

export type ShellView =
  | "sessions"
  | "review"
  | "archive"
  | "notes"
  | "health"
  | "cloud"
  | "variants"
  | "kraddies"
  | "settings";

export type ShellSectionView = Exclude<ShellView, "sessions">;

export type ViewMark = { glyph: GlyphName } | { icon: string };

export type ViewEntry = {
  view: ShellView;
  label: string;
  mark: ViewMark;
  shortcut?: ShortcutAction;
  separated?: boolean;
};

export const SESSIONS_LABEL = "Sessions";

export const VIEW_ENTRIES: readonly ViewEntry[] = [
  { view: "sessions", label: SESSIONS_LABEL, mark: { glyph: "sessions" } },
  { view: "notes", label: "Notes", mark: { glyph: "note" }, shortcut: "notes", separated: true },
  { view: "review", label: "Review", mark: { glyph: "review" }, shortcut: "review" },
  { view: "variants", label: "Variants", mark: { glyph: "variants" }, shortcut: "variants" },
  { view: "archive", label: "Archive", mark: { icon: "book-open-01" }, shortcut: "archive" },
  { view: "kraddies", label: "Kraddies", mark: { glyph: "kraddies" }, shortcut: "kraddies", separated: true },
  { view: "cloud", label: "Cloud", mark: { icon: "cloud" }, shortcut: "cloud" },
  { view: "health", label: "Harness health", mark: { icon: "checkmark-circle-02" } },
  { view: "settings", label: "Settings", mark: { glyph: "settings" }, shortcut: "settings", separated: true },
];

export function shellClass(view: ShellView, sessionOpen: boolean): string {
  if (view === "sessions") return sessionOpen ? "at-session" : "at-list";
  if (view === "review") return "at-review";
  return `at-${view}`;
}
