import type { Hue } from "../../protocol/Hue";
import type { SessionIcon } from "../../protocol/SessionIcon";
import type { SessionLook } from "../../protocol/SessionLook";

export const SESSION_ICONS: readonly SessionIcon[] = [
  "folder",
  "terminal",
  "book",
  "note",
  "flag",
  "branch",
  "layers",
  "home",
  "spark",
  "chat",
  "tasks",
  "diamond",
  "plug",
  "people",
  "flow",
  "target",
];

export const HUES: readonly Hue[] = [
  "blue",
  "purple",
  "pink",
  "red",
  "orange",
  "yellow",
  "green",
  "teal",
  "gray",
];

const SESSION_ICON: Record<SessionIcon, string> = {
  folder: "folder-01",
  terminal: "computer-terminal-01",
  book: "book-open-01",
  note: "note-01",
  flag: "flag-02",
  branch: "git-branch",
  layers: "layers-01",
  home: "home-01",
  spark: "ai-magic",
  chat: "bubble-chat",
  tasks: "task-done-01",
  diamond: "diamond-01",
  plug: "plug-socket",
  people: "user-group",
  flow: "flow-connection",
  target: "target-02",
};

export const HUE_TOKENS: Record<Hue, string> = {
  blue: "--krad-web-hue-blue",
  purple: "--krad-web-hue-purple",
  pink: "--krad-web-hue-pink",
  red: "--krad-web-hue-red",
  orange: "--krad-web-hue-orange",
  yellow: "--krad-web-hue-yellow",
  green: "--krad-web-hue-green",
  teal: "--krad-web-hue-teal",
  gray: "--krad-text-muted",
};

const DEFAULT_SESSION_ICON: SessionIcon = "layers";

export function sessionIcon(icon: SessionIcon | null | undefined): string {
  return SESSION_ICON[icon ?? DEFAULT_SESSION_ICON];
}

export function sessionHueClass(color: Hue | null | undefined): string | undefined {
  return color ? `hue-${color}` : undefined;
}

export function sessionGlyphClass(look: SessionLook | undefined): string {
  const hue = sessionHueClass(look?.color);
  return hue ? `session-glyph ${hue}` : "session-glyph";
}
