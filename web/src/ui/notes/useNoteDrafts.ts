import { useEffect, useRef, useState } from "react";
import type { AppStore } from "../../state/store";
import { saveNote } from "./notesFiles";

export const AUTOSAVE_AFTER = 700;
const VAULT_ERROR = "The vault could not be read.";

export function useNoteDrafts(
  store: AppStore,
  environment: string,
  root: string | undefined,
  canDrive: boolean,
  refresh: () => void,
) {
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [dirty, setDirty] = useState<ReadonlySet<string>>(() => new Set());
  const [saving, setSaving] = useState<ReadonlySet<string>>(() => new Set());
  const [errors, setErrors] = useState<Record<string, string>>({});
  const latest = useRef(drafts);
  latest.current = drafts;

  useEffect(() => {
    if (!canDrive || dirty.size === 0) return;
    const timer = window.setTimeout(() => {
      for (const path of dirty) {
        const value = latest.current[path];
        if (value !== undefined) void save(path, value);
      }
    }, AUTOSAVE_AFTER);
    return () => window.clearTimeout(timer);
  }, [dirty, canDrive, environment, root]);

  function clearError(path: string) {
    setErrors((previous) => {
      if (previous[path] === undefined) return previous;
      const next = { ...previous };
      delete next[path];
      return next;
    });
  }

  async function save(path: string, value: string) {
    if (!canDrive || !root) return;
    setSaving((previous) => new Set(previous).add(path));
    clearError(path);
    try {
      await saveNote(store, environment, root, path, value);
      setDirty((previous) => {
        if (latest.current[path] !== value) return previous;
        const next = new Set(previous);
        next.delete(path);
        return next;
      });
      refresh();
    } catch (error) {
      setErrors((previous) => ({ ...previous, [path]: error instanceof Error ? error.message : VAULT_ERROR }));
    } finally {
      setSaving((previous) => {
        const next = new Set(previous);
        next.delete(path);
        return next;
      });
    }
  }

  function change(path: string, value: string) {
    setDrafts((previous) => ({ ...previous, [path]: value }));
    setDirty((previous) => new Set(previous).add(path));
    clearError(path);
  }

  function forget(paths: readonly string[]) {
    const matches = (candidate: string) => paths.some((path) => candidate === path || candidate.startsWith(`${path}/`));
    setDrafts((previous) => {
      const next = { ...previous };
      for (const path of Object.keys(next)) if (matches(path)) delete next[path];
      return next;
    });
    setDirty((previous) => new Set([...previous].filter((path) => !matches(path))));
    setSaving((previous) => new Set([...previous].filter((path) => !matches(path))));
    setErrors((previous) => {
      const next = { ...previous };
      for (const path of Object.keys(next)) if (matches(path)) delete next[path];
      return next;
    });
  }

  return { drafts, dirty, saving, errors, setDrafts, save, change, forget };
}
