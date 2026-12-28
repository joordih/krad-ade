import { useState } from "react";
import type { Answer } from "../../protocol/Answer";
import type { Command } from "../../protocol/Command";
import type { DirEntry } from "../../protocol/DirEntry";
import type { FileOpening } from "../../protocol/FileOpening";
import type { FileView } from "../../protocol/FileView";
import {
  createFileCommand,
  createFolderCommand,
  deleteFileCommand,
  fileCommand,
  moveFileCommand,
  readFileCommand,
  renameFileCommand,
} from "../../state/commands/files";
import { confirmDialog, DIALOG_DELETE, promptDialog } from "../../state/dialogs";
import type { AppStore, RuntimeKey } from "../../state/store";
import { messageOf, pushToast } from "../../state/toasts";
import { upload } from "../../runtime/http";
import { warn } from "../primitives/send";
import {
  freeName,
  pastePlan,
  takenCandidates,
  type FileClipboard,
} from "./clipboard";
import type { UploadState } from "./uploadProgress";
import { canMoveInto, joinPath, parentOf, relativePath } from "../../state/paths";
import { entryNameError } from "./treeRows";

const NEW_FILE_TITLE = "New file";
const NEW_FOLDER_TITLE = "New folder";
const NAME_PLACEHOLDER = "File or folder name";
const RENAME_TITLE = "Rename";
const MOVE_TITLE = "Move to folder";
const MOVE_PLACEHOLDER = "/path/to/folder";
const COPY_FAILED = "The path could not be copied.";
const COPIED = "Path copied.";
const DELETE_TITLE = "Delete permanently?";
const DELETE_TEXT = "This cannot be undone. Folders are deleted with everything in them.";
const MOVE_BLOCKED = "Pick a folder outside this entry.";
const MOVE_EMPTY = "Enter a folder.";
const UPLOAD_FAILED = "The file could not be uploaded.";
const CUT_SUFFIX = "cut.";
const COPY_SUFFIX = "copied.";
const PASTE_SUFFIX = "pasted.";
const COPY_UNREADABLE = "This file cannot be copied as text.";
const COPY_TOO_LARGE = "This file is too large to copy in the browser.";
const COPY_CREATE_FAILED = "The copy could not be created.";
const COPY_WRITE_FAILED = "The copy could not be written.";
const COPY_FOLDERS = "Folders cannot be copied yet.";
const COPY_INTO_SELF = "A folder cannot be moved into itself.";
const ALREADY_HERE = "Those items are already in this folder.";
const MAX_COPY_BYTES = 2_000_000;
const DETAIL_LIMIT = 5;

function itemCount(count: number): string {
  return `${count} ${count === 1 ? "item" : "items"}`;
}

export function useFileActions({
  store,
  runtime,
  environment,
  root,
  onOpen,
  onRefresh,
  onExpand,
}: {
  store: AppStore;
  runtime: RuntimeKey;
  environment: string;
  root: string;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
  onRefresh: () => void;
  onExpand: (path: string) => void;
}) {
  const canDrive = (store.client(runtime)?.permissions ?? []).includes("drive");
  const [clipboard, setClipboard] = useState<FileClipboard | undefined>(undefined);
  const [uploading, setUploading] = useState<UploadState | undefined>(undefined);

  async function send(command: Command): Promise<boolean> {
    try {
      const reply = await store.send(runtime, command);
      if (reply.outcome === "accepted") return true;
      pushToast({ level: "error", text: reply.message });
      return false;
    } catch (error) {
      warn(error);
      pushToast({ level: "error", text: messageOf(error) });
      return false;
    }
  }

  async function request(command: Command): Promise<Answer | undefined> {
    try {
      return await store.ask(runtime, command);
    } catch (error) {
      warn(error);
      pushToast({ level: "error", text: messageOf(error) });
      return undefined;
    }
  }

  function reload(dir: string) {
    void store.loadFolder(runtime, environment, dir).catch(warn);
  }

  function changed(...dirs: string[]) {
    for (const dir of new Set(dirs)) reload(dir);
    onRefresh();
  }

  async function askName(title: string, initialValue = ""): Promise<string | undefined> {
    const value = await promptDialog({
      title,
      detail: "The name must be a single path segment.",
      confirmLabel: title,
      initialValue,
      placeholder: NAME_PLACEHOLDER,
      validate: entryNameError,
    });
    return value === null ? undefined : value.trim();
  }

  async function createFile(dir: string) {
    if (!canDrive) return;
    const name = await askName(NEW_FILE_TITLE);
    if (name === undefined) return;
    if (!(await send(createFileCommand(environment, dir, name)))) return;
    changed(dir);
    onOpen(joinPath(dir, name), "edit", "pinned");
  }

  async function createFolder(dir: string) {
    if (!canDrive) return;
    const name = await askName(NEW_FOLDER_TITLE);
    if (name === undefined) return;
    if (!(await send(createFolderCommand(environment, dir, name)))) return;
    const path = joinPath(dir, name);
    changed(dir);
    onExpand(path);
    reload(path);
  }

  async function rename(entry: DirEntry) {
    if (!canDrive) return;
    const name = await askName(RENAME_TITLE, entry.name);
    if (name === undefined || name === entry.name) return;
    if (!(await send(renameFileCommand(environment, entry.path, name)))) return;
    const parent = parentOf(entry.path);
    if (parent) changed(parent);
  }

  function cut(entries: readonly DirEntry[]) {
    if (!canDrive || entries.length === 0) return;
    setClipboard({ mode: "cut", entries: [...entries] });
    pushToast({ level: "info", text: `${itemCount(entries.length)} ${CUT_SUFFIX}` });
  }

  function copy(entries: readonly DirEntry[]) {
    if (!canDrive || entries.length === 0) return;
    setClipboard({ mode: "copy", entries: [...entries] });
    pushToast({ level: "info", text: `${itemCount(entries.length)} ${COPY_SUFFIX}` });
  }

  async function copyFile(entry: DirEntry, dir: string, reserved: Set<string>): Promise<boolean> {
    const read = await request(readFileCommand(environment, entry.path));
    if (read?.kind !== "file_text") {
      pushToast({ level: "warning", text: `${entry.name}: ${COPY_UNREADABLE}` });
      return false;
    }
    if (read.truncated || read.len > MAX_COPY_BYTES) {
      pushToast({ level: "warning", text: `${entry.name}: ${COPY_TOO_LARGE}` });
      return false;
    }
    const takenAnswer = await request(
      fileCommand(environment, { verb: "taken", dir, names: takenCandidates(entry.name) }),
    );
    if (takenAnswer?.kind !== "taken") return false;
    const taken = new Set(takenAnswer.names);
    for (const name of reserved) taken.add(name);
    const chosen = freeName(entry.name, taken);
    if (!(await send(createFileCommand(environment, dir, chosen)))) {
      pushToast({ level: "warning", text: `${entry.name}: ${COPY_CREATE_FAILED}` });
      return false;
    }
    const written = await request(
      fileCommand(environment, { verb: "write", path: joinPath(dir, chosen), text: read.text }),
    );
    if (written?.kind !== "written") {
      pushToast({ level: "warning", text: `${entry.name}: ${COPY_WRITE_FAILED}` });
      return false;
    }
    reserved.add(chosen);
    return true;
  }

  async function paste(dir: string): Promise<boolean> {
    if (!canDrive || !clipboard) return false;
    const plan = pastePlan(clipboard, dir);
    if (plan.moves.length === 0 && plan.copies.length === 0) {
      if (plan.folders > 0) pushToast({ level: "warning", text: COPY_FOLDERS });
      else if (plan.invalid > 0) pushToast({ level: "warning", text: COPY_INTO_SELF });
      else if (plan.unchanged > 0) pushToast({ level: "info", text: ALREADY_HERE });
      return false;
    }
    const parents = new Set<string>([dir]);
    const moved = new Set<string>();
    for (const entry of plan.moves) {
      const parent = parentOf(entry.path);
      if (parent) parents.add(parent);
      if (await send(moveFileCommand(environment, entry.path, dir))) moved.add(entry.path);
    }
    const reserved = new Set<string>();
    let copied = 0;
    for (const entry of plan.copies) {
      if (await copyFile(entry, dir, reserved)) copied += 1;
    }
    const count = moved.size + copied;
    changed(...parents);
    if (count > 0) {
      onExpand(dir);
      pushToast({ level: "success", text: `${itemCount(count)} ${PASTE_SUFFIX}` });
    }
    if (plan.folders > 0) pushToast({ level: "warning", text: COPY_FOLDERS });
    if (plan.invalid > 0) pushToast({ level: "warning", text: COPY_INTO_SELF });
    if (clipboard.mode === "cut" && plan.moves.every((entry) => moved.has(entry.path))) {
      setClipboard(undefined);
    }
    return count > 0;
  }

  function deleteDetail(entries: readonly DirEntry[]): string {
    const shown = entries.slice(0, DETAIL_LIMIT).map((entry) => relativePath(root, entry.path));
    const rest = entries.length - shown.length;
    const more = rest > 0 ? `\n… and ${rest} more` : "";
    return `${shown.join("\n")}${more}\n\n${DELETE_TEXT}`;
  }

  async function removeMany(entries: readonly DirEntry[]): Promise<boolean> {
    if (!canDrive || entries.length === 0) return false;
    const accepted = await confirmDialog({
      title: DELETE_TITLE,
      detail: deleteDetail(entries),
      confirmLabel: DIALOG_DELETE,
      tone: "destructive",
    });
    if (!accepted) return false;
    const parents = new Set<string>();
    let removed = 0;
    for (const entry of entries) {
      const parent = parentOf(entry.path);
      if (parent) parents.add(parent);
      if (await send(deleteFileCommand(environment, entry.path))) removed += 1;
    }
    if (removed > 0) changed(...parents);
    return removed > 0;
  }

  async function moveMany(entries: readonly DirEntry[]): Promise<boolean> {
    if (!canDrive || entries.length === 0) return false;
    const single = entries.length === 1 ? entries[0] : undefined;
    const initial = single ? (parentOf(single.path) ?? root) : root;
    const detail = single
      ? `Move ${relativePath(root, single.path)} into another folder.`
      : `Move ${itemCount(entries.length)} into another folder.`;
    const target = await promptDialog({
      title: MOVE_TITLE,
      detail,
      confirmLabel: MOVE_TITLE,
      initialValue: initial,
      placeholder: MOVE_PLACEHOLDER,
      validate: (value) => {
        const path = value.trim();
        if (path === "") return MOVE_EMPTY;
        return entries.every((entry) => canMoveInto(entry.path, path)) ? undefined : MOVE_BLOCKED;
      },
    });
    if (target === null) return false;
    const into = target.trim();
    const parents = new Set<string>([into]);
    let moved = 0;
    for (const entry of entries) {
      const parent = parentOf(entry.path);
      if (parent) parents.add(parent);
      if (await send(moveFileCommand(environment, entry.path, into))) moved += 1;
    }
    if (moved > 0) {
      changed(...parents);
      onExpand(into);
    }
    return moved > 0;
  }

  async function copyPath(path: string) {
    try {
      await navigator.clipboard.writeText(path);
      pushToast({ level: "success", text: COPIED });
    } catch (error) {
      warn(error);
      pushToast({ level: "error", text: COPY_FAILED });
    }
  }

  async function moveInto(source: string, target: string) {
    if (!canDrive || !canMoveInto(source, target)) return;
    if (!(await send(moveFileCommand(environment, source, target)))) return;
    const parent = parentOf(source);
    changed(...[parent, target].filter((dir): dir is string => dir !== undefined));
    onExpand(target);
  }

  async function uploadFiles(dir: string, files: readonly File[]) {
    if (!canDrive || files.length === 0) return;
    const total = files.reduce((sum, file) => sum + file.size, 0);
    let uploaded = 0;
    let completed = 0;
    try {
      for (const file of files) {
        setUploading({ items: files.length, done: uploaded, name: file.name, sent: completed, total });
        try {
          await upload(environment, dir, file, (sent) => {
            setUploading({
              items: files.length,
              done: uploaded,
              name: file.name,
              sent: completed + Math.min(sent, file.size),
              total,
            });
          });
          uploaded += 1;
          completed += file.size;
          setUploading({ items: files.length, done: uploaded, name: file.name, sent: completed, total });
        } catch (error) {
          warn(error);
          pushToast({ level: "error", text: `${file.name}: ${messageOf(error) || UPLOAD_FAILED}` });
        }
      }
    } finally {
      setUploading(undefined);
    }
    if (uploaded > 0) {
      changed(dir);
      pushToast({ level: "success", text: `${uploaded} ${uploaded === 1 ? "file" : "files"} uploaded.` });
    }
  }

  return {
    canDrive,
    clipboard,
    uploading,
    createFile,
    createFolder,
    rename,
    copyPath,
    moveInto,
    cut,
    copy,
    paste,
    removeMany,
    moveMany,
    uploadFiles,
  };
}

export type FileActions = ReturnType<typeof useFileActions>;
