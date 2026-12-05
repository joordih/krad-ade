import type { DirEntry } from "../../protocol/DirEntry";
import { parentOf } from "./treeRows";

export type ClipboardMode = "cut" | "copy";

export type FileClipboard = {
  mode: ClipboardMode;
  entries: readonly DirEntry[];
};

export type PastePlan = {
  moves: DirEntry[];
  copies: DirEntry[];
  unchanged: number;
  folders: number;
  invalid: number;
};

const PATH_SEPARATOR = "/";
const COPY_STEM = " copy";
const COPY_TRIES = 20;

function within(parent: string, child: string): boolean {
  return child === parent || child.startsWith(`${parent}${PATH_SEPARATOR}`);
}

export function pastePlan(clipboard: FileClipboard, target: string): PastePlan {
  const plan: PastePlan = { moves: [], copies: [], unchanged: 0, folders: 0, invalid: 0 };
  for (const entry of clipboard.entries) {
    if (clipboard.mode === "cut") {
      if (entry.kind === "directory" && within(entry.path, target)) {
        plan.invalid += 1;
      } else if (parentOf(entry.path) === target) {
        plan.unchanged += 1;
      } else {
        plan.moves.push(entry);
      }
      continue;
    }
    if (entry.kind === "directory") {
      plan.folders += 1;
      continue;
    }
    plan.copies.push(entry);
  }
  return plan;
}

export function pasteDestination(selection: readonly DirEntry[], root: string): string {
  const only = selection.length === 1 ? selection[0] : undefined;
  return only?.kind === "directory" ? only.path : root;
}

function splitName(name: string): [string, string] {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? [name.slice(0, dot), name.slice(dot)] : [name, ""];
}

export function takenCandidates(name: string, tries = COPY_TRIES): string[] {
  const [stem, extension] = splitName(name);
  const names = [name];
  for (let index = 1; index <= tries; index += 1) {
    const suffix = index === 1 ? COPY_STEM : `${COPY_STEM} ${index}`;
    names.push(`${stem}${suffix}${extension}`);
  }
  return names;
}

export function freeName(name: string, taken: ReadonlySet<string>): string {
  const known = new Set([...taken].map((candidate) => candidate.toLowerCase()));
  const candidates = takenCandidates(name);
  return candidates.find((candidate) => !known.has(candidate.toLowerCase())) ?? name;
}
