import type { Command } from "../../protocol/Command";
import type { FileAsk } from "../../protocol/FileAsk";

export const MAX_READ_BYTES = 8 * 1024 * 1024;

export function fileCommand(environment: string, ask: FileAsk): Command {
  return { area: "file", environment, ask };
}

export function indexFilesCommand(environment: string, root: string): Command {
  return fileCommand(environment, { verb: "index", root });
}

export function listFolderCommand(environment: string, dir: string): Command {
  return fileCommand(environment, { verb: "list", dir });
}

export function watchFolderCommand(environment: string, dir: string): Command {
  return fileCommand(environment, { verb: "watch", dir });
}

export function unwatchFolderCommand(environment: string, dir: string): Command {
  return fileCommand(environment, { verb: "unwatch", dir });
}

export function readFileCommand(environment: string, path: string): Command {
  return {
    area: "file",
    environment,
    ask: {
      verb: "read",
      path,
      from: 0,
      limit: MAX_READ_BYTES,
      over: "truncate",
    },
  };
}

export function createFileCommand(environment: string, dir: string, name: string): Command {
  return fileCommand(environment, { verb: "create_file", dir, name });
}

export function createFolderCommand(environment: string, dir: string, name: string): Command {
  return fileCommand(environment, { verb: "create_dir", dir, name });
}

export function renameFileCommand(environment: string, path: string, name: string): Command {
  return fileCommand(environment, { verb: "rename", path, name });
}

export function moveFileCommand(environment: string, path: string, into: string): Command {
  return fileCommand(environment, { verb: "move", path, into });
}

export function deleteFileCommand(environment: string, path: string): Command {
  return fileCommand(environment, { verb: "delete", path });
}
