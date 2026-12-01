import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import type { Branch } from "../../protocol/Branch";
import type { Worktree } from "../../protocol/Worktree";
import {
  CREATE_WORKTREE,
  OPEN_AS_WORKTREE,
  SEARCH_BRANCHES,
  branchLabel,
  searchBranches,
  worktreeName,
  type BranchSection,
} from "../../state/branches";
import { Icon } from "../primitives/Icon";

const CLOSE = "Close";
const CANCEL = "Cancel";
const CREATE = "Create";
const NAME = "Name";
const NO_BRANCHES = "No branches";

function useEscape(onClose: () => void) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
}

function Dialog({
  title,
  onClose,
  children,
  className,
}: {
  title: string;
  onClose: () => void;
  children: React.ReactNode;
  className?: string;
}) {
  useEscape(onClose);
  return createPortal(
    <>
      <button className="dialog-scrim" title={CLOSE} aria-label={CLOSE} onClick={onClose} />
      <div className={className ? `dialog ${className}` : "dialog"} role="dialog" aria-modal="true" aria-label={title}>
        <div className="dialog-head">
          <span className="dialog-title">{title}</span>
          <button className="round" title={CLOSE} aria-label={CLOSE} onClick={onClose}>
            <Icon name="cancel-01" size="sm" />
          </button>
        </div>
        {children}
      </div>
    </>,
    document.body,
  );
}

export function NameDialog({
  title,
  onClose,
  onCreate,
}: {
  title: string;
  onClose: () => void;
  onCreate: (name: string) => void;
}) {
  const [name, setName] = useState("");
  const create = () => {
    const trimmed = name.trim();
    if (!trimmed) return;
    onCreate(trimmed);
  };
  return (
    <Dialog title={title} onClose={onClose} className="name-dialog">
      <input
        className="name-input"
        aria-label={NAME}
        placeholder={NAME}
        value={name}
        autoFocus
        onChange={(event) => setName(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") create();
        }}
      />
      <div className="dialog-actions">
        <button className="dialog-button" onClick={onClose}>
          {CANCEL}
        </button>
        <button className="dialog-button primary" disabled={name.trim() === ""} onClick={create}>
          {CREATE}
        </button>
      </div>
    </Dialog>
  );
}

function BranchRow({
  branch,
  onCheckOut,
  onWorktree,
}: {
  branch: Branch;
  onCheckOut: (branch: Branch) => void;
  onWorktree: (branch: Branch) => void;
}) {
  return (
    <div className="branch-entry">
      <button className="branch-pick" onClick={() => onCheckOut(branch)}>
        <Icon name="git-branch" size="sm" />
        <span className="branch-name">{branchLabel(branch)}</span>
        {branch.upstream && <span className="branch-upstream">{branch.upstream}</span>}
        {branch.is_head && <Icon name="tick-02" size="sm" tone="strong" />}
      </button>
      <button className="branch-worktree" title={OPEN_AS_WORKTREE} aria-label={OPEN_AS_WORKTREE} onClick={() => onWorktree(branch)}>
        <Icon name="arrow-expand-01" size="sm" />
      </button>
    </div>
  );
}

export function BranchSwitcher({
  branches,
  worktrees,
  onClose,
  onCheckOut,
  onWorktree,
  onCreateWorktree,
}: {
  branches: readonly Branch[];
  worktrees: readonly Worktree[];
  onClose: () => void;
  onCheckOut: (branch: Branch) => void;
  onWorktree: (branch: Branch) => void;
  onCreateWorktree: (name: string) => void;
}) {
  const [query, setQuery] = useState("");
  const sections: BranchSection[] = searchBranches(branches, worktrees, query);
  const name = worktreeName(query);
  return (
    <Dialog title={SEARCH_BRANCHES} onClose={onClose} className="branch-switcher">
      <input
        className="branch-search"
        aria-label={SEARCH_BRANCHES}
        placeholder={SEARCH_BRANCHES}
        value={query}
        autoFocus
        onChange={(event) => setQuery(event.target.value)}
      />
      <div className="branch-list">
        {sections.map((section) => (
          <div key={section.title} className="branch-section">
            <div className="branch-section-title">{section.title}</div>
            {section.branches.map((branch) => (
              <BranchRow key={`${branch.place.place}/${branch.name}`} branch={branch} onCheckOut={onCheckOut} onWorktree={onWorktree} />
            ))}
          </div>
        ))}
        {sections.length === 0 && <div className="branch-note">{NO_BRANCHES}</div>}
        {name !== "" && (
          <div className="branch-section">
            <button className="branch-create" onClick={() => onCreateWorktree(name)}>
              <Icon name="folder-01" size="sm" />
              <span>{CREATE_WORKTREE}</span>
              <span className="branch-upstream">{name}</span>
            </button>
          </div>
        )}
      </div>
    </Dialog>
  );
}
