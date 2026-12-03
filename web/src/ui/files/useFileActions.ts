import type { Command } from "../../protocol/Command";
import type { DirEntry } from "../../protocol/DirEntry";
import type { FileOpening } from "../../protocol/FileOpening";
import type { FileView } from "../../protocol/FileView";
import {
  createFileCommand,
  createFolderCommand,
  deleteFileCommand,
  moveFileCommand,
  renameFileCommand,
} from "../../state/commands/files";
import { confirmDialog, DIALOG_DELETE, promptDialog } from "../../state/dialogs";
import type { AppStore, RuntimeKey } from "../../state/store";
import { messageOf, pushToast } from "../../state/toasts";
import { upload } from "../../runtime/http";
import { warn } from "../primitives/send";
import { canMoveInto, entryNameError, joinPath, parentOf, relativePath } from "./treeRows";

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

  async function move(entry: DirEntry) {
    if (!canDrive) return;
    const initial = parentOf(entry.path) ?? root;
    const target = await promptDialog({
      title: MOVE_TITLE,
      detail: `Move ${relativePath(root, entry.path)} into another folder.`,
      confirmLabel: MOVE_TITLE,
      initialValue: initial,
      placeholder: MOVE_PLACEHOLDER,
      validate: (value) => {
        const path = value.trim();
        if (path === "") return MOVE_EMPTY;
        return canMoveInto(entry.path, path) ? undefined : MOVE_BLOCKED;
      },
    });
    if (target === null) return;
    const into = target.trim();
    if (!(await send(moveFileCommand(environment, entry.path, into)))) return;
    const parent = parentOf(entry.path);
    changed(...[parent, into].filter((dir): dir is string => dir !== undefined));
    onExpand(into);
  }

  async function remove(entry: DirEntry) {
    if (!canDrive) return;
    const accepted = await confirmDialog({
      title: DELETE_TITLE,
      detail: `${relativePath(root, entry.path)}\n\n${DELETE_TEXT}`,
      confirmLabel: DIALOG_DELETE,
      tone: "destructive",
    });
    if (!accepted) return;
    if (!(await send(deleteFileCommand(environment, entry.path)))) return;
    const parent = parentOf(entry.path);
    if (parent) changed(parent);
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
    let uploaded = 0;
    for (const file of files) {
      try {
        await upload(environment, dir, file);
        uploaded += 1;
      } catch (error) {
        warn(error);
        pushToast({ level: "error", text: `${file.name}: ${messageOf(error) || UPLOAD_FAILED}` });
      }
    }
    if (uploaded > 0) {
      changed(dir);
      pushToast({ level: "success", text: `${uploaded} ${uploaded === 1 ? "file" : "files"} uploaded.` });
    }
  }

  return { canDrive, createFile, createFolder, rename, move, remove, copyPath, moveInto, uploadFiles };
}

export type FileActions = ReturnType<typeof useFileActions>;
