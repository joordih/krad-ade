export type TerminalMenuAction =
  | "copy"
  | "paste"
  | "selectAll"
  | "clear"
  | "find"
  | "bottom"
  | "interrupt"
  | "copyMode";

export type TerminalMenuEntry = { action: TerminalMenuAction; label: string; disabled: boolean };

export function terminalMenu(copyMode: boolean, hasSelection: boolean): TerminalMenuEntry[] {
  return [
    { action: "copy", label: "Copy", disabled: !hasSelection },
    { action: "paste", label: "Paste", disabled: false },
    { action: "selectAll", label: "Select all", disabled: false },
    { action: "clear", label: "Clear", disabled: false },
    { action: "find", label: "Find", disabled: false },
    { action: "bottom", label: "Scroll to bottom", disabled: false },
    { action: "interrupt", label: "Interrupt", disabled: false },
    { action: "copyMode", label: copyMode ? "Exit copy mode" : "Enter copy mode", disabled: false },
  ];
}
