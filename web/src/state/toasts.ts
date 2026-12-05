import type { ErrorCode } from "../protocol/ErrorCode";
import type { Problem } from "../protocol/Problem";
import type { ToastLifetime } from "../protocol/ToastLifetime";

export type ToastLevel = "info" | "success" | "warning" | "error";

export type ToastAction = {
  label: string;
  run: () => void;
};

export type Toast = {
  id: number;
  key: string;
  level: ToastLevel;
  text: string;
  action?: ToastAction;
  bornAt: number;
  heldSince: number | null;
};

export type ToastInput = {
  level?: ToastLevel;
  text: string;
  action?: ToastAction;
  key?: string;
};

export type Toasts = {
  shown: readonly Toast[];
};

export type ToastMenuAction = "copy" | "dismiss" | "dismiss-all" | "move" | "reset";

export type ToastMenuItem = {
  action: ToastMenuAction;
  label: string;
  icon: string;
};

export const TOAST_MENU_ITEMS: readonly ToastMenuItem[] = [
  { action: "copy", label: "Copy message", icon: "copy-01" },
  { action: "dismiss", label: "Dismiss", icon: "cancel-01" },
  { action: "dismiss-all", label: "Dismiss all", icon: "notification-off-01" },
  { action: "move", label: "Move notifications", icon: "drag-drop" },
  { action: "reset", label: "Reset placement", icon: "refresh" },
];

export function toastMenuItems(): ToastMenuItem[] {
  return [...TOAST_MENU_ITEMS];
}

export const TOAST_LIMIT = 5;
export const TOAST_LIFETIME_MS = 6000;
export const TOAST_SHORT_MS = 3000;
export const TOAST_LONG_MS = 12_000;
export const TOAST_UNTIL_CLOSED = Number.POSITIVE_INFINITY;

type Listener = () => void;

const EMPTY: Toasts = { shown: [] };

function keyOf(input: ToastInput): string {
  return input.key ?? `${input.level ?? "info"}\n${input.text.trim()}`;
}

export function expired(toast: Toast, lifetime: number, now: number): boolean {
  return toast.heldSince === null && now - toast.bornAt >= lifetime;
}

export function lifetimeOf(lifetime: ToastLifetime | undefined): number {
  switch (lifetime) {
    case "short":
      return TOAST_SHORT_MS;
    case "long":
      return TOAST_LONG_MS;
    case "until_closed":
      return TOAST_UNTIL_CLOSED;
    case "normal":
    case undefined:
      return TOAST_LIFETIME_MS;
  }
}

export class ToastStore {
  private state: Toasts = EMPTY;
  private readonly listeners = new Set<Listener>();
  private nextId = 1;

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  snapshot = (): Toasts => this.state;

  push(input: ToastInput, now = Date.now()): number | undefined {
    const text = input.text.trim();
    if (text === "") return undefined;
    const level = input.level ?? "info";
    const key = keyOf({ ...input, text, level });
    const existing = this.state.shown.find((toast) => toast.key === key);
    if (existing) {
      this.set({
        shown: this.state.shown.map((toast) =>
          toast.id === existing.id ? { ...toast, level, text, action: input.action ?? toast.action, bornAt: now, heldSince: null } : toast,
        ),
      });
      return existing.id;
    }
    const id = this.nextId++;
    const toast: Toast = { id, key, level, text, action: input.action, bornAt: now, heldSince: null };
    const shown = [...this.state.shown, toast];
    this.set({ shown: shown.slice(Math.max(0, shown.length - TOAST_LIMIT)) });
    return id;
  }

  dismiss(id: number): boolean {
    const shown = this.state.shown.filter((toast) => toast.id !== id);
    if (shown.length === this.state.shown.length) return false;
    this.set({ shown });
    return true;
  }

  clear(): void {
    if (this.state.shown.length > 0) this.set(EMPTY);
  }

  hold(id: number, held: boolean, now = Date.now()): void {
    let changed = false;
    const shown = this.state.shown.map((toast) => {
      if (toast.id !== id) return toast;
      if (held && toast.heldSince === null) {
        changed = true;
        return { ...toast, heldSince: now };
      }
      if (!held && toast.heldSince !== null) {
        changed = true;
        return { ...toast, bornAt: toast.bornAt + (now - toast.heldSince), heldSince: null };
      }
      return toast;
    });
    if (changed) this.set({ shown });
  }

  expire(now = Date.now(), lifetime = TOAST_LIFETIME_MS): number {
    const shown = this.state.shown.filter((toast) => !expired(toast, lifetime, now));
    const gone = this.state.shown.length - shown.length;
    if (gone > 0) this.set({ shown });
    return gone;
  }

  private set(state: Toasts): void {
    this.state = state;
    for (const listener of this.listeners) listener();
  }
}

export const toasts = new ToastStore();

export function pushToast(input: ToastInput): number | undefined {
  return toasts.push(input);
}

export function problemLevel(code: ErrorCode | string): ToastLevel {
  return code === "busy" || code === "already_answered" ? "warning" : "error";
}

export function pushProblem(problem: Problem): void {
  toasts.push({ level: problemLevel(problem.code), text: problem.message });
}

export function messageOf(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return String(error);
}
