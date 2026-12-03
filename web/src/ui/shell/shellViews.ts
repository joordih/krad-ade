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

export type ShellSection = {
  view: ShellSectionView;
  label: string;
  open: string;
  close: string;
  icon: string;
};

export const SESSIONS_LABEL = "Sessions";

export const SHELL_SECTIONS: readonly ShellSection[] = [
  {
    view: "review",
    label: "Review",
    open: "Review merge requests",
    close: "Close review",
    icon: "git-pull-request",
  },
  {
    view: "archive",
    label: "Archive",
    open: "Open the group's Archive",
    close: "Close Archive",
    icon: "book-open-01",
  },
  {
    view: "notes",
    label: "Notes",
    open: "Open the group's Notes",
    close: "Close Notes",
    icon: "note-01",
  },
  {
    view: "health",
    label: "Harness health",
    open: "Harness health",
    close: "Close harness health",
    icon: "checkmark-circle-02",
  },
  {
    view: "cloud",
    label: "Cloud",
    open: "Cloud runners and sessions",
    close: "Close cloud",
    icon: "cloud",
  },
  {
    view: "variants",
    label: "Variants",
    open: "Compare variants",
    close: "Close variants",
    icon: "workflow-square-10",
  },
  {
    view: "kraddies",
    label: "Kraddies",
    open: "Kraddies and automations",
    close: "Close Kraddies",
    icon: "kraddie",
  },
  {
    view: "settings",
    label: "Settings",
    open: "Open settings",
    close: "Close settings",
    icon: "settings-02",
  },
];

const LABELS = new Map<ShellView, string>([
  ["sessions", SESSIONS_LABEL],
  ...SHELL_SECTIONS.map((section) => [section.view, section.label] as const),
]);

export function shellLabel(view: ShellView): string {
  return LABELS.get(view) ?? SESSIONS_LABEL;
}

export function shellClass(view: ShellView, sessionOpen: boolean): string {
  if (view === "sessions") return sessionOpen ? "at-session" : "at-list";
  if (view === "review") return "at-review";
  return `at-${view}`;
}
