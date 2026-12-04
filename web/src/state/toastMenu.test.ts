import { describe, expect, it } from "vitest";
import { TOAST_MENU_ITEMS, toastMenuItems } from "./toasts";

describe("toast context menu", () => {
  it("offers every desktop action in a stable order", () => {
    expect(toastMenuItems().map((item) => item.action)).toEqual(["copy", "dismiss", "dismiss-all", "move", "reset"]);
    expect(toastMenuItems().map((item) => item.label)).toEqual([
      "Copy message",
      "Dismiss",
      "Dismiss all",
      "Move notifications",
      "Reset placement",
    ]);
    expect(toastMenuItems().map((item) => item.icon)).toEqual([
      "copy-01",
      "cancel-01",
      "notification-off-01",
      "drag-drop",
      "refresh",
    ]);
  });

  it("returns a copy so callers cannot mutate the shared menu", () => {
    const items = toastMenuItems();
    items.pop();
    expect(TOAST_MENU_ITEMS).toHaveLength(5);
  });
});
