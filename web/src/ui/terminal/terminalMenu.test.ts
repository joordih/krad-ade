import { describe, expect, it } from "vitest";
import { terminalMenu } from "./terminalMenu";

describe("terminal context menu", () => {
  it("offers the desktop actions in order", () => {
    const menu = terminalMenu(false, true);
    expect(menu.map((entry) => entry.label)).toEqual([
      "Copy",
      "Paste",
      "Select all",
      "Clear",
      "Find",
      "Scroll to bottom",
      "Interrupt",
      "Enter copy mode",
    ]);
    expect(menu.every((entry) => !entry.disabled)).toBe(true);
  });

  it("disables copy without a selection and flips the copy mode label", () => {
    const menu = terminalMenu(true, false);
    expect(menu[0]).toEqual({ action: "copy", label: "Copy", disabled: true });
    expect(menu.at(-1)).toEqual({ action: "copyMode", label: "Exit copy mode", disabled: false });
  });
});
