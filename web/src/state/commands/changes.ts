import type { ChangesAct } from "../../protocol/ChangesAct";
import type { Command } from "../../protocol/Command";
import type { FilePatch } from "../../protocol/FilePatch";
import type { HunkFingerprint } from "../../protocol/HunkFingerprint";

export function changesCommand(environment: string, session: number, act: ChangesAct): Command {
  return { area: "changes", environment, session, act };
}

export function readSessionChangesCommand(environment: string, session: number): Command {
  return changesCommand(environment, session, { verb: "read" });
}

export function captureSessionChangesCommand(environment: string, session: number): Command {
  return changesCommand(environment, session, { verb: "capture" });
}

export function restartSessionChangesCommand(environment: string, session: number): Command {
  return changesCommand(environment, session, { verb: "restart" });
}

export function revertChangesCommand(
  environment: string,
  session: number,
  patch: FilePatch,
  hunk: number | null,
): Command {
  return changesCommand(environment, session, { verb: "revert", patch, hunk });
}

export function acceptChangesCommand(
  environment: string,
  session: number,
  hunks: readonly HunkFingerprint[],
): Command {
  return changesCommand(environment, session, { verb: "accept", hunks: [...hunks] });
}

export function unacceptChangesCommand(
  environment: string,
  session: number,
  hunks: readonly HunkFingerprint[],
): Command {
  return changesCommand(environment, session, { verb: "unaccept", hunks: [...hunks] });
}

export function toggleReviewedCommands(
  environment: string,
  session: number,
  hunks: readonly HunkFingerprint[],
  reviewed: boolean,
): Command {
  return reviewed
    ? unacceptChangesCommand(environment, session, hunks)
    : acceptChangesCommand(environment, session, hunks);
}
