import { describe, expect, it, vi } from "vitest";
import { cancelLabelOf, confirmLabelOf, DialogStore, promptError } from "./dialogs";

describe("dialog store", () => {
  it("shows a confirmation and resolves it with the answer", async () => {
    const store = new DialogStore();
    const answer = store.confirm({ title: "Close this session?", detail: "Its chats close with it." });
    expect(store.snapshot().current).toMatchObject({ kind: "confirm", options: { title: "Close this session?" } });
    store.answer(true);
    await expect(answer).resolves.toBe(true);
    expect(store.snapshot().current).toBeUndefined();
  });

  it("resolves a cancelled confirmation with false", async () => {
    const store = new DialogStore();
    const answer = store.confirm({ title: "Discard changes?", tone: "destructive" });
    store.cancel();
    await expect(answer).resolves.toBe(false);
  });

  it("shows one dialog at a time and answers them in the order they were asked", async () => {
    const store = new DialogStore();
    const first = store.confirm({ title: "First" });
    const second = store.confirm({ title: "Second" });
    expect(store.snapshot().current?.options.title).toBe("First");
    store.answer(true);
    await expect(first).resolves.toBe(true);
    expect(store.snapshot().current?.options.title).toBe("Second");
    store.answer(false);
    await expect(second).resolves.toBe(false);
    expect(store.snapshot().current).toBeUndefined();
  });

  it("resolves a prompt with the typed value or null when cancelled", async () => {
    const store = new DialogStore();
    const typed = store.prompt({ title: "Rename group", initialValue: "main" });
    expect(store.snapshot().current).toMatchObject({ kind: "prompt", options: { initialValue: "main" } });
    store.answer(true, "krad-ade");
    await expect(typed).resolves.toBe("krad-ade");

    const cancelled = store.prompt({ title: "New tag" });
    store.cancel();
    await expect(cancelled).resolves.toBeNull();
  });

  it("reports validation errors for the current prompt only", () => {
    const store = new DialogStore();
    void store.prompt({
      title: "New branch",
      validate: (value) => (value.trim() === "" ? "A branch needs a name." : undefined),
    });
    const current = store.snapshot().current;
    expect(promptError(current, " ")).toBe("A branch needs a name.");
    expect(promptError(current, "feat")).toBeUndefined();
    expect(promptError(undefined, "anything")).toBeUndefined();
  });

  it("falls back to the desktop's labels and destructive tone", () => {
    expect(confirmLabelOf({ title: "Quiet" })).toBe("Confirm");
    expect(confirmLabelOf({ title: "Delete", tone: "destructive" })).toBe("Delete");
    expect(confirmLabelOf({ title: "Delete", tone: "destructive", confirmLabel: "Remove" })).toBe("Remove");
    expect(cancelLabelOf({ title: "Quiet", cancelLabel: "Keep" })).toBe("Keep");
    expect(cancelLabelOf({ title: "Quiet" })).toBe("Cancel");
  });

  it("tells subscribers when the shown dialog changes", () => {
    const store = new DialogStore();
    const heard = vi.fn();
    const stop = store.subscribe(heard);
    void store.confirm({ title: "One" });
    void store.confirm({ title: "Two" });
    store.answer(true);
    store.cancel();
    expect(heard).toHaveBeenCalledTimes(3);
    stop();
  });
});
