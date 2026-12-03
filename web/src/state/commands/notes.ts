import type { Answer } from "../../protocol/Answer";
import type { Command } from "../../protocol/Command";
import type { FileAsk } from "../../protocol/FileAsk";
import type { VaultEntry } from "../../protocol/VaultEntry";
import type { VaultNoteText } from "../../protocol/VaultNoteText";
import { attachmentParts } from "../noteFormat";
import { fileCommand } from "./files";

export const MAX_ATTACHMENT_BYTES = 8 * 1024 * 1024;
export const VAULT_DIR = "docs/notes";

export type VaultRead = { entries: VaultEntry[]; notes: VaultNoteText[] };

export function vaultFilePath(root: string, path: string): string {
  const base = root.replace(/\/+$/, "");
  return path === "" ? `${base}/${VAULT_DIR}` : `${base}/${VAULT_DIR}/${path}`;
}

export function vaultCommand(environment: string, root: string): Command {
  return fileCommand(environment, { verb: "vault", root });
}

export function createNoteCommand(environment: string, root: string, folder: string, title: string): Command {
  return fileCommand(environment, { verb: "create_note", root, folder, title });
}

export function createVaultFolderCommand(environment: string, root: string, folder: string, name: string): Command {
  return fileCommand(environment, { verb: "create_vault_folder", root, folder, name });
}

export function writeNoteCommand(environment: string, root: string, path: string, text: string): Command {
  return fileCommand(environment, { verb: "write_note", root, path, text });
}

export function renameVaultFileCommand(environment: string, root: string, path: string, name: string): Command {
  return fileCommand(environment, { verb: "rename", path: vaultFilePath(root, path), name });
}

export function moveVaultFileCommand(environment: string, root: string, path: string, into: string): Command {
  return fileCommand(environment, {
    verb: "move",
    path: vaultFilePath(root, path),
    into: vaultFilePath(root, into),
  });
}

export function deleteVaultFileCommand(environment: string, root: string, path: string): Command {
  return fileCommand(environment, { verb: "delete", path: vaultFilePath(root, path) });
}

export function attachmentAsk(root: string, name: string, bytes: readonly number[]): FileAsk | undefined {
  const parts = attachmentParts(name);
  if (!parts) return undefined;
  return { verb: "save_attachment", root, stem: parts.stem, extension: parts.extension, bytes: [...bytes] };
}

export function saveAttachmentCommand(environment: string, root: string, name: string, bytes: readonly number[]): Command | undefined {
  const ask = attachmentAsk(root, name, bytes);
  return ask ? fileCommand(environment, ask) : undefined;
}

export function vaultRead(answer: Answer): VaultRead | undefined {
  if (answer.kind !== "vault") return undefined;
  return { entries: answer.entries, notes: answer.notes };
}
