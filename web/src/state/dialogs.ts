export type DialogTone = "default" | "destructive";

export type ConfirmOptions = {
  title: string;
  detail?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  tone?: DialogTone;
};

export type PromptOptions = ConfirmOptions & {
  initialValue?: string;
  placeholder?: string;
  validate?: (value: string) => string | undefined;
};

export type ConfirmRequest = {
  id: number;
  kind: "confirm";
  options: ConfirmOptions;
};

export type PromptRequest = {
  id: number;
  kind: "prompt";
  options: PromptOptions;
};

export type DialogRequest = ConfirmRequest | PromptRequest;

export type Dialogs = {
  current: DialogRequest | undefined;
};

type Listener = () => void;

type Entry = {
  request: DialogRequest;
  finish: (accepted: boolean, value: string) => void;
};

const EMPTY: Dialogs = { current: undefined };

export const DIALOG_CONFIRM = "Confirm";
export const DIALOG_DELETE = "Delete";
export const DIALOG_CANCEL = "Cancel";

export function confirmLabelOf(options: ConfirmOptions): string {
  return options.confirmLabel ?? (options.tone === "destructive" ? DIALOG_DELETE : DIALOG_CONFIRM);
}

export function cancelLabelOf(options: ConfirmOptions): string {
  return options.cancelLabel ?? DIALOG_CANCEL;
}

export function promptError(request: DialogRequest | undefined, value: string): string | undefined {
  if (request?.kind !== "prompt") return undefined;
  return request.options.validate?.(value);
}

export class DialogStore {
  private queue: Entry[] = [];
  private state: Dialogs = EMPTY;
  private readonly listeners = new Set<Listener>();
  private nextId = 1;

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  snapshot = (): Dialogs => this.state;

  confirm(options: ConfirmOptions): Promise<boolean> {
    return new Promise((resolve) => {
      this.enqueue(
        { id: this.nextId++, kind: "confirm", options },
        (accepted) => resolve(accepted),
      );
    });
  }

  prompt(options: PromptOptions): Promise<string | null> {
    return new Promise((resolve) => {
      this.enqueue(
        { id: this.nextId++, kind: "prompt", options },
        (accepted, value) => resolve(accepted ? value : null),
      );
    });
  }

  answer(accepted: boolean, value = ""): void {
    const entry = this.queue.shift();
    if (!entry) return;
    this.publish();
    entry.finish(accepted, value);
  }

  cancel(): void {
    this.answer(false);
  }

  private enqueue(request: DialogRequest, finish: (accepted: boolean, value: string) => void): void {
    this.queue.push({ request, finish });
    this.publish();
  }

  private publish(): void {
    const current = this.queue[0]?.request;
    if (current?.id === this.state.current?.id) return;
    this.state = { current };
    for (const listener of this.listeners) listener();
  }
}

export const dialogs = new DialogStore();

export function confirmDialog(options: ConfirmOptions): Promise<boolean> {
  return dialogs.confirm(options);
}

export function promptDialog(options: PromptOptions): Promise<string | null> {
  return dialogs.prompt(options);
}
