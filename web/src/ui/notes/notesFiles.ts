import type { Command } from "../../protocol/Command";
import {
  MAX_ATTACHMENT_BYTES,
  createNoteCommand,
  createVaultFolderCommand,
  deleteVaultFileCommand,
  moveVaultFileCommand,
  renameVaultFileCommand,
  saveAttachmentCommand,
  writeNoteCommand,
} from "../../state/commands/notes";
import { LOCAL, type AppStore } from "../../state/store";

const TOO_LARGE = "That file is too large to attach.";

async function ask(store: AppStore, command: Command) {
  const answer = await store.ask(LOCAL, command);
  if (answer.kind === "failed") throw new Error(answer.message);
  return answer;
}

export async function saveNote(store: AppStore, environment: string, root: string, path: string, text: string): Promise<void> {
  await ask(store, writeNoteCommand(environment, root, path, text));
}

export async function createNoteFile(store: AppStore, environment: string, root: string, folder: string, title: string): Promise<string | undefined> {
  const answer = await ask(store, createNoteCommand(environment, root, folder, title));
  return answer.kind === "note_added" ? answer.name : undefined;
}

export async function createFolderFile(store: AppStore, environment: string, root: string, folder: string, name: string): Promise<string | undefined> {
  const answer = await ask(store, createVaultFolderCommand(environment, root, folder, name));
  return answer.kind === "note_added" ? answer.name : undefined;
}

export async function renameFile(store: AppStore, environment: string, root: string, path: string, name: string): Promise<void> {
  await ask(store, renameVaultFileCommand(environment, root, path, name));
}

export async function moveFile(store: AppStore, environment: string, root: string, path: string, into: string): Promise<void> {
  await ask(store, moveVaultFileCommand(environment, root, path, into));
}

export async function deleteFile(store: AppStore, environment: string, root: string, path: string): Promise<void> {
  await ask(store, deleteVaultFileCommand(environment, root, path));
}

export async function uploadFile(store: AppStore, environment: string, root: string, file: File): Promise<string | undefined> {
  if (file.size > MAX_ATTACHMENT_BYTES) throw new Error(TOO_LARGE);
  const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
  const command = saveAttachmentCommand(environment, root, file.name, bytes);
  if (!command) return undefined;
  const answer = await ask(store, command);
  return answer.kind === "note_added" ? answer.name : undefined;
}
