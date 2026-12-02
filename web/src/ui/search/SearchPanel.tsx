import { useEffect, useRef, useState } from "react";
import type { FileMatches } from "../../protocol/FileMatches";
import type { FileOpening } from "../../protocol/FileOpening";
import type { FileView } from "../../protocol/FileView";
import { replaceFilesCommand, searchFilesCommand, undoReplaceCommand } from "../../state/commands/search";
import { confirmDialog } from "../../state/dialogs";
import {
  boundedUndos,
  dismissFile,
  emptySearch,
  planQuestion,
  planReplaceAll,
  planReplaceFile,
  planStillHolds,
  queryKey,
  replacementMessages,
  replacementReport,
  replaceOutcomes,
  SEARCH_DELAY_MS,
  searchQuery,
  toggleCollapsed,
  TRUNCATED_NOTICE,
  undoMessages,
  undoOutcomes,
  undoReport,
  type SearchState,
} from "../../state/search";
import type { AppStore, RuntimeKey } from "../../state/store";
import { messageOf, pushToast } from "../../state/toasts";
import { useWide } from "../shell/useWide";
import { SearchFilters, SearchFindRow, SearchReplaceRow } from "./SearchFields";
import { SearchResults } from "./SearchResults";

const UNEXPECTED_SEARCH = "The search did not return any results.";
const UNEXPECTED_REPLACE = "The replacement did not return any outcome.";
const UNEXPECTED_UNDO = "The undo did not return any outcome.";
const REPLACE_DETAIL = "These changes are written to the files in the group's folder.";
const REPLACE_LABEL = "Replace";

export function SearchPanel({
  store,
  runtime,
  environment,
  root,
  onOpen,
}: {
  store: AppStore;
  runtime: RuntimeKey;
  environment: string;
  root: string;
  onOpen: (path: string, view: FileView, opening: FileOpening) => void;
}) {
  const wide = useWide();
  const [state, setState] = useState<SearchState>(emptySearch);
  const [replaceOpen, setReplaceOpen] = useState(false);
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [run, setRun] = useState(0);
  const latest = useRef(state);
  const generation = useRef(0);
  const query = searchQuery(state);
  const key = queryKey(query);
  const pattern = state.pattern.trim();
  const canDrive = (store.client(runtime)?.permissions ?? []).includes("drive");
  const canReplaceAll = (state.matches?.files.length ?? 0) > 0;

  useEffect(() => {
    latest.current = state;
  });

  useEffect(() => {
    const ticket = generation.current + 1;
    generation.current = ticket;
    if (pattern === "") {
      setState((previous) =>
        previous.searching || previous.matches || previous.failure
          ? { ...previous, searching: false, matches: undefined, failure: undefined }
          : previous,
      );
      return;
    }
    setState((previous) => ({ ...previous, searching: true, matches: undefined, failure: undefined }));
    const timer = window.setTimeout(() => {
      void store
        .ask(runtime, searchFilesCommand(environment, root, query))
        .then((answer) => {
          if (generation.current !== ticket) return;
          setState((previous) => {
            if (answer.kind === "project_matches") {
              return { ...previous, searching: false, matches: answer.matches, failure: undefined };
            }
            if (answer.kind === "failed") {
              return { ...previous, searching: false, matches: undefined, failure: answer.message };
            }
            return { ...previous, searching: false, matches: undefined, failure: UNEXPECTED_SEARCH };
          });
        })
        .catch((error: unknown) => {
          if (generation.current !== ticket) return;
          setState((previous) => ({
            ...previous,
            searching: false,
            matches: undefined,
            failure: messageOf(error),
          }));
        });
    }, SEARCH_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [key, run, root, environment, runtime, store]);

  function change(patch: Partial<SearchState>) {
    setState((previous) => ({ ...previous, ...patch }));
  }

  async function applyReplace(files: readonly FileMatches[]) {
    const current = latest.current;
    if (!canDrive || current.replacing || files.length === 0) return;
    const replacement = current.replacement;
    setState((previous) => ({ ...previous, replacing: true, undos: undefined }));
    const paths = files.map((file) => file.path);
    try {
      const answer = await store.ask(runtime, replaceFilesCommand(environment, files, replacement));
      const outcomes = replaceOutcomes(answer);
      if (!outcomes) {
        pushToast({
          level: "error",
          text: answer.kind === "failed" ? answer.message : UNEXPECTED_REPLACE,
        });
        return;
      }
      const report = replacementReport(paths, outcomes);
      const undos = boundedUndos(report.undos);
      for (const text of replacementMessages(report, undos !== undefined)) pushToast({ level: "info", text });
      setState((previous) => ({ ...previous, undos }));
    } catch (error) {
      pushToast({ level: "error", text: messageOf(error) });
    } finally {
      setState((previous) => ({ ...previous, replacing: false }));
      setRun((count) => count + 1);
    }
  }

  async function askReplaceAll() {
    const found = latest.current.matches;
    const plan = planReplaceAll(found);
    if (!plan) {
      if (found?.truncated) pushToast({ level: "warning", text: TRUNCATED_NOTICE });
      return;
    }
    if (!canDrive) return;
    const accepted = await confirmDialog({
      title: planQuestion(plan),
      detail: REPLACE_DETAIL,
      confirmLabel: REPLACE_LABEL,
      tone: "destructive",
    });
    if (!accepted) return;
    const current = latest.current.matches;
    if (!planStillHolds(plan, current) || !current) return;
    await applyReplace(current.files);
  }

  async function replaceFile(file: FileMatches) {
    if (!canDrive) return;
    if (planReplaceFile(file).matches === 0) return;
    await applyReplace([file]);
  }

  async function undoLastReplace() {
    const current = latest.current;
    const undos = current.undos;
    if (!undos || current.replacing) return;
    setState((previous) => ({ ...previous, replacing: true, undos: undefined }));
    try {
      const answer = await store.ask(runtime, undoReplaceCommand(environment, undos));
      const outcomes = undoOutcomes(answer);
      if (!outcomes) {
        pushToast({
          level: "error",
          text: answer.kind === "failed" ? answer.message : UNEXPECTED_UNDO,
        });
        return;
      }
      const report = undoReport(
        undos.map((undo) => undo.path),
        outcomes,
      );
      for (const text of undoMessages(report)) pushToast({ level: "info", text });
    } catch (error) {
      pushToast({ level: "error", text: messageOf(error) });
    } finally {
      setState((previous) => ({ ...previous, replacing: false }));
      setRun((count) => count + 1);
    }
  }

  function toggleFile(path: string) {
    setState((previous) => ({ ...previous, collapsed: toggleCollapsed(previous.collapsed, path) }));
  }

  function dismiss(path: string) {
    setState((previous) =>
      previous.matches ? { ...previous, matches: dismissFile(previous.matches, path) } : previous,
    );
  }

  return (
    <div className="search-panel">
      <div className="search-form">
        <SearchFindRow
          state={state}
          autoFocus={wide}
          replaceOpen={replaceOpen}
          filtersOpen={filtersOpen}
          onChange={change}
          onToggleReplace={() => setReplaceOpen((open) => !open)}
          onToggleFilters={() => setFiltersOpen((open) => !open)}
        />
        {replaceOpen && (
          <SearchReplaceRow
            state={state}
            canDrive={canDrive}
            canReplaceAll={canReplaceAll}
            onChange={change}
            onReplaceAll={askReplaceAll}
            onUndo={undoLastReplace}
          />
        )}
        {filtersOpen && <SearchFilters include={state.include} exclude={state.exclude} onChange={change} />}
      </div>
      <SearchResults
        state={state}
        canDrive={canDrive}
        replaceOpen={replaceOpen}
        onOpen={onOpen}
        onToggleFile={toggleFile}
        onReplaceFile={replaceFile}
        onDismissFile={dismiss}
      />
    </div>
  );
}
