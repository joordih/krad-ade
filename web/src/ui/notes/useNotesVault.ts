import { useEffect, useRef, useState } from "react";
import type { VaultEntry } from "../../protocol/VaultEntry";
import type { VaultNoteText } from "../../protocol/VaultNoteText";
import { vaultCommand, vaultRead } from "../../state/commands/notes";
import { buildVaultIndex, type VaultIndex } from "../../state/notes";
import { LOCAL, type AppStore } from "../../state/store";

export const VAULT_POLL = 2000;
export const VAULT_NOT_SENT = "The runtime did not send the vault.";

export type NotesVault = {
  status: "loading" | "ready" | "error";
  entries: VaultEntry[];
  notes: VaultNoteText[];
  index: VaultIndex;
  error: string | undefined;
};

const EMPTY_INDEX = buildVaultIndex([]);
const EMPTY: NotesVault = { status: "loading", entries: [], notes: [], index: EMPTY_INDEX, error: undefined };

function signatureOf(entries: readonly VaultEntry[], notes: readonly VaultNoteText[]): string {
  const folders = entries.map((entry) => `${entry.path}:${entry.kind}`).join("\u0001");
  const texts = notes.map((note) => `${note.path}\u0000${note.text}`).join("\u0001");
  return `${folders}\u0002${texts}`;
}

export function useNotesVault(
  store: AppStore,
  environment: string | undefined,
  root: string | undefined,
): { vault: NotesVault; refresh: () => void } {
  const [vault, setVault] = useState<NotesVault>(EMPTY);
  const [tick, setTick] = useState(0);
  const signature = useRef<string>("");

  useEffect(() => {
    if (!environment || !root) {
      signature.current = "";
      setVault(EMPTY);
      return;
    }
    let live = true;
    const load = () => {
      store
        .ask(LOCAL, vaultCommand(environment, root))
        .then((answer) => {
          if (!live) return;
          const read = vaultRead(answer);
          if (!read) throw new Error(VAULT_NOT_SENT);
          const next = signatureOf(read.entries, read.notes);
          if (next === signature.current) return;
          signature.current = next;
          setVault({ status: "ready", ...read, index: buildVaultIndex(read.notes), error: undefined });
        })
        .catch((error: unknown) => {
          if (!live) return;
          const message = error instanceof Error ? error.message : VAULT_NOT_SENT;
          setVault((previous) => ({ ...previous, status: previous.status === "ready" ? "ready" : "error", error: message }));
        });
    };
    load();
    const timer = window.setInterval(load, VAULT_POLL);
    return () => {
      live = false;
      window.clearInterval(timer);
    };
  }, [store, environment, root, tick]);

  return { vault, refresh: () => setTick((value) => value + 1) };
}
