import type { Command } from "../../protocol/Command";
import type { FileMatches } from "../../protocol/FileMatches";
import type { ProjectQuery } from "../../protocol/ProjectQuery";
import type { ReplaceUndo } from "../../protocol/ReplaceUndo";
import { fileCommand } from "./files";

export const SEARCH_LIMIT = 2000;

export function searchFilesCommand(
  environment: string,
  root: string,
  query: ProjectQuery,
  limit = SEARCH_LIMIT,
): Command {
  return fileCommand(environment, { verb: "search", root, query, limit });
}

export function replaceFilesCommand(
  environment: string,
  files: readonly FileMatches[],
  replacement: string,
): Command {
  return fileCommand(environment, { verb: "replace", files: [...files], replacement });
}

export function undoReplaceCommand(environment: string, undos: readonly ReplaceUndo[]): Command {
  return fileCommand(environment, { verb: "undo_replace", undos: [...undos] });
}
