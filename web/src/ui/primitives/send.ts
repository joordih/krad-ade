import type { Command } from "../../protocol/Command";
import type { AppStore, RuntimeKey } from "../../state/store";
import { messageOf, toasts } from "../../state/toasts";

export function warn(error: unknown): void {
  console.warn(error);
}

export function sendCommand(store: AppStore, runtime: RuntimeKey, command: Command | undefined): void {
  if (command) void store.send(runtime, command).catch(failed);
}

export function sendCommands(store: AppStore, runtime: RuntimeKey, commands: readonly Command[]): void {
  for (const command of commands) sendCommand(store, runtime, command);
}

function failed(error: unknown): void {
  warn(error);
  toasts.push({ level: "error", text: messageOf(error) });
}
