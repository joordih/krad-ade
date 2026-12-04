import { describe, expect, it, vi } from "vitest";
import type { Problem } from "../protocol/Problem";
import { expired, lifetimeOf, messageOf, problemLevel, pushProblem, TOAST_LIFETIME_MS, TOAST_LIMIT, ToastStore, toasts } from "./toasts";

function problem(code: Problem["code"]): Problem {
  return { scope: { on: "runtime" }, code, message: `a ${code} problem` };
}

describe("toast store", () => {
  it("shows what was pushed with its level and trims the text", () => {
    const store = new ToastStore();
    store.push({ text: "  saved  ", level: "success" }, 1000);
    expect(store.snapshot().shown).toHaveLength(1);
    expect(store.snapshot().shown[0]).toMatchObject({ level: "success", text: "saved", bornAt: 1000, heldSince: null });
  });

  it("ignores empty text and defaults to info", () => {
    const store = new ToastStore();
    expect(store.push({ text: "   " })).toBeUndefined();
    store.push({ text: "hello" });
    expect(store.snapshot().shown[0]?.level).toBe("info");
  });

  it("keeps the newest five and drops the oldest", () => {
    const store = new ToastStore();
    for (let index = 0; index < TOAST_LIMIT + 2; index += 1) store.push({ text: `toast ${index}` });
    const shown = store.snapshot().shown;
    expect(shown).toHaveLength(TOAST_LIMIT);
    expect(shown[0]?.text).toBe("toast 2");
    expect(shown[TOAST_LIMIT - 1]?.text).toBe(`toast ${TOAST_LIMIT + 1}`);
  });

  it("dedups the same text and level, restarting its life instead of stacking a twin", () => {
    const store = new ToastStore();
    const first = store.push({ text: "Offline", level: "error" }, 1000);
    const again = store.push({ text: "Offline", level: "error" }, 4000);
    expect(again).toBe(first);
    expect(store.snapshot().shown).toHaveLength(1);
    expect(store.snapshot().shown[0]?.bornAt).toBe(4000);
  });

  it("keeps toasts with different levels or explicit keys apart", () => {
    const store = new ToastStore();
    store.push({ text: "Offline", level: "error" });
    store.push({ text: "Offline", level: "warning" });
    store.push({ text: "First", key: "send" });
    store.push({ text: "Second", key: "other" });
    expect(store.snapshot().shown).toHaveLength(4);
  });

  it("expires after its lifetime but not while the pointer holds it", () => {
    const store = new ToastStore();
    store.push({ text: "saved" }, 0);
    expect(store.expire(TOAST_LIFETIME_MS - 1)).toBe(0);
    store.hold(store.snapshot().shown[0]?.id ?? 0, true, 1000);
    expect(store.expire(60_000)).toBe(0);
    store.hold(store.snapshot().shown[0]?.id ?? 0, false, 61_000);
    const shown = store.snapshot().shown[0];
    expect(expired(shown!, TOAST_LIFETIME_MS, 62_000)).toBe(false);
    expect(store.expire(66_000)).toBe(1);
    expect(store.snapshot().shown).toHaveLength(0);
  });

  it("dismisses one toast by id and clears them all", () => {
    const store = new ToastStore();
    const kept = store.push({ text: "kept" });
    const gone = store.push({ text: "gone" });
    expect(store.dismiss(gone ?? 0)).toBe(true);
    expect(store.dismiss(gone ?? 0)).toBe(false);
    expect(store.snapshot().shown.map((toast) => toast.id)).toEqual([kept]);
    store.clear();
    expect(store.snapshot().shown).toHaveLength(0);
  });

  it("tells subscribers when the stack changes", () => {
    const store = new ToastStore();
    const heard = vi.fn();
    const stop = store.subscribe(heard);
    store.push({ text: "one" });
    store.hold(store.snapshot().shown[0]?.id ?? 0, true, 10);
    store.expire(TOAST_LIFETIME_MS + 10);
    store.clear();
    expect(heard).toHaveBeenCalledTimes(3);
    stop();
  });
});

describe("problems become toasts", () => {  it("makes a problem the user can wait out a warning and the rest errors", () => {
    expect(problemLevel("busy")).toBe("warning");
    expect(problemLevel("already_answered")).toBe("warning");
    expect(problemLevel("unsupported")).toBe("error");
    expect(problemLevel("failed")).toBe("error");
  });

  it("pushes the runtime's message onto the shared stack", () => {
    toasts.clear();
    pushProblem(problem("unavailable"));
    const shown = toasts.snapshot().shown;
    expect(shown).toHaveLength(1);
    expect(shown[0]).toMatchObject({ level: "error", text: "a unavailable problem" });
    toasts.clear();
  });

  it("describes an unknown thrown value", () => {
    expect(messageOf(new Error("boom"))).toBe("boom");
    expect(messageOf("plain")).toBe("plain");
    expect(messageOf(7)).toBe("7");
  });
});

describe("toast lifetime settings", () => {
  it("maps the runtime's lifetime to milliseconds and never expires until closed", () => {
    expect(lifetimeOf("short")).toBe(3000);
    expect(lifetimeOf("normal")).toBe(TOAST_LIFETIME_MS);
    expect(lifetimeOf("long")).toBe(12_000);
    expect(lifetimeOf(undefined)).toBe(TOAST_LIFETIME_MS);
    expect(lifetimeOf("until_closed")).toBe(Number.POSITIVE_INFINITY);
  });
});
