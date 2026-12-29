import type { Command } from "../../protocol/Command";
import { closesMissingTerminal } from "../../state/commands/sessions";
import type { AppStore, RuntimeKey } from "../../state/store";
import { messageOf } from "../../state/toasts";

export function warn(error: unknown): void {
  console.warn(error);
}

export async function sendCommand(store: AppStore, runtime: RuntimeKey, command: Command | undefined): Promise<boolean> {
  if (!command) return true;
  try {
    const reply = await store.send(runtime, command);
    if (reply.outcome === "refused" && !closesMissingTerminal(command, reply)) {
      store.notify(reply.message, reply.code);
      return false;
    }
    return true;
  } catch (error) {
    warn(error);
    store.notify(messageOf(error));
    return false;
  }
}

export async function sendCommands(store: AppStore, runtime: RuntimeKey, commands: readonly Command[]): Promise<boolean> {
  for (const command of commands) {
    if (!(await sendCommand(store, runtime, command))) return false;
  }
  return true;
}
