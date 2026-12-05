import { createElement, useMemo, useRef, useState, type ChangeEvent, type KeyboardEvent, type ReactNode } from "react";
import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { MAX_ATTACHMENT_BYTES } from "../../state/commands/notes";
import { findMatches, noteShortcutOf, stepMatch } from "../../state/noteFind";
import { attachmentLink, applyFormat, insertSnippet, type NoteFormat } from "../../state/noteFormat";
import { noteAttachmentPath } from "../../state/noteMedia";
import { parseNote, wikiToMarkdown } from "../../state/noteSyntax";
import { Icon } from "../primitives/Icon";
import { noteUrlTransform, WIKI_PREFIX } from "./noteLink";

export type NoteMode = "source" | "reading" | "split";

export const NOTE_MODES: readonly NoteMode[] = ["source", "reading", "split"];

export const NOTE_MODE_LABELS: Record<NoteMode, string> = { source: "Source", reading: "Reading", split: "Split" };

const REMARK_PLUGINS = [remarkGfm];
const EDITOR_PLACEHOLDER = "Write in Markdown…";
const ATTACH_LABEL = "Attach a file";
const TOO_LARGE = "That file is too large to attach.";
const UPLOAD_FAILED = "That file could not be attached.";
const FIND = "Find in note";
const FIND_PLACEHOLDER = "Find in note";
const NO_MATCHES = "No matches";
const PREVIOUS = "Previous match";
const NEXT = "Next match";
const CLOSE_FIND = "Close find";
const TOOLS: ReadonlyArray<{ format: NoteFormat; label: string; glyph: string }> = [
  { format: "bold", label: "Bold", glyph: "B" },
  { format: "italic", label: "Italic", glyph: "I" },
  { format: "strike", label: "Strikethrough", glyph: "S" },
  { format: "heading", label: "Heading", glyph: "H2" },
  { format: "bullet", label: "Bulleted list", glyph: "•" },
  { format: "number", label: "Numbered list", glyph: "1." },
  { format: "task", label: "Task list", glyph: "☑" },
  { format: "quote", label: "Quote", glyph: "❝" },
  { format: "code", label: "Inline code", glyph: "<>" },
  { format: "code_block", label: "Code block", glyph: "{}" },
  { format: "link", label: "Link", glyph: "Link" },
  { format: "divider", label: "Divider", glyph: "—" },
];

type MarkdownNode = { position?: { start?: { line?: number } } };
type HeadingProps = { node?: MarkdownNode; children?: ReactNode };
type AnchorProps = { href?: string; children?: ReactNode };

function headingTag(level: number) {
  return function Heading({ node, children }: HeadingProps) {
    const line = node?.position?.start?.line;
    const id = line === undefined ? undefined : `notes-h-${line - 1}`;
    return createElement(`h${level}`, { id }, children as ReactNode);
  };
}

export function NoteEditor({
  path,
  text,
  mode,
  canDrive,
  onChange,
  onWiki,
  onUpload,
  onAttachment,
  onSave,
}: {
  path: string;
  text: string;
  mode: NoteMode;
  canDrive: boolean;
  onChange: (text: string) => void;
  onWiki: (target: string, heading: string | undefined, markdown?: boolean) => void;
  onUpload: (file: File) => Promise<string | undefined>;
  onAttachment: (path: string) => void;
  onSave: () => void;
}) {
  const area = useRef<HTMLTextAreaElement | null>(null);
  const file = useRef<HTMLInputElement | null>(null);
  const [uploadError, setUploadError] = useState<string>();
  const [findOpen, setFindOpen] = useState(false);
  const [findQuery, setFindQuery] = useState("");
  const [findAt, setFindAt] = useState(0);
  const body = useMemo(() => wikiToMarkdown(parseNote(text).body), [text]);
  const matches = useMemo(() => findMatches(text, findQuery), [findQuery, text]);
  const shownMatch = matches.length === 0 ? 0 : Math.min(findAt, matches.length - 1);

  function follow(href: string | undefined) {
    if (!href) return;
    if (href.startsWith(WIKI_PREFIX)) {
      const raw = decodeURIComponent(href.slice(WIKI_PREFIX.length));
      const at = raw.indexOf("#");
      if (at < 0) onWiki(raw, undefined);
      else onWiki(raw.slice(0, at), raw.slice(at + 1));
      return;
    }
    if (href.startsWith("#")) return;
    if (/^(https?:|mailto:)/i.test(href)) {
      window.open(href, "_blank", "noopener,noreferrer");
      return;
    }
    const at = href.indexOf("#");
    const target = (at < 0 ? href : href.slice(0, at)).replace(/%20/g, " ");
    const heading = at < 0 ? undefined : href.slice(at + 1);
    const attachment = noteAttachmentPath(path, target);
    if (attachment) {
      onAttachment(attachment);
      return;
    }
    onWiki(target, heading, true);
  }

  const components: Components = {
    h1: headingTag(1),
    h2: headingTag(2),
    h3: headingTag(3),
    h4: headingTag(4),
    h5: headingTag(5),
    h6: headingTag(6),
    a: ({ href, children }: AnchorProps) => (
      <a
        href={href}
        onClick={(event) => {
          event.preventDefault();
          follow(href);
        }}
      >
        {children}
      </a>
    ),
  };

  function format(kind: NoteFormat) {
    const element = area.current;
    const start = element?.selectionStart ?? text.length;
    const end = element?.selectionEnd ?? start;
    const edit = applyFormat(text, start, end, kind);
    onChange(edit.text);
    window.requestAnimationFrame(() => {
      element?.focus();
      element?.setSelectionRange(edit.start, edit.end);
    });
  }

  function openFind() {
    const element = area.current;
    const start = element?.selectionStart ?? 0;
    const end = element?.selectionEnd ?? 0;
    const picked = end > start ? text.slice(start, end) : "";
    if (picked !== "" && !picked.includes("\n")) setFindQuery(picked);
    setFindAt(0);
    setFindOpen(true);
  }

  function closeFind() {
    setFindOpen(false);
    setFindQuery("");
    setFindAt(0);
    area.current?.focus();
  }

  function seek(delta: number) {
    if (matches.length === 0) return;
    const next = stepMatch(findAt, matches.length, delta);
    setFindAt(next);
    const found = matches[next];
    if (!found) return;
    window.requestAnimationFrame(() => {
      area.current?.focus();
      area.current?.setSelectionRange(found.start, found.end);
    });
  }

  function shortcut(event: KeyboardEvent<HTMLTextAreaElement>) {
    const found = noteShortcutOf(event);
    if (!found) return;
    if (found === "save") {
      if (!canDrive) return;
      event.preventDefault();
      onSave();
      return;
    }
    if (found === "find") {
      event.preventDefault();
      openFind();
      return;
    }
    if (!canDrive) return;
    event.preventDefault();
    format(found);
  }

  async function attach(chosen: File | undefined) {
    if (!chosen || !canDrive) return;
    setUploadError(undefined);
    if (chosen.size > MAX_ATTACHMENT_BYTES) {
      setUploadError(TOO_LARGE);
      return;
    }
    const vaultPath = await onUpload(chosen);
    if (!vaultPath) {
      setUploadError(UPLOAD_FAILED);
      return;
    }
    const element = area.current;
    const start = element?.selectionStart ?? text.length;
    const end = element?.selectionEnd ?? start;
    const edit = insertSnippet(text, start, end, attachmentLink(path, vaultPath));
    onChange(edit.text);
    window.requestAnimationFrame(() => {
      element?.focus();
      element?.setSelectionRange(edit.start, edit.end);
    });
  }

  const source = (
    <textarea
      ref={area}
      className="notes-source"
      value={text}
      spellCheck={false}
      readOnly={!canDrive}
      aria-label="Note source"
      placeholder={EDITOR_PLACEHOLDER}
      onChange={(event: ChangeEvent<HTMLTextAreaElement>) => onChange(event.target.value)}
      onKeyDown={shortcut}
    />
  );

  const reading = (
    <div className="notes-reading">
      <Markdown remarkPlugins={REMARK_PLUGINS} components={components} urlTransform={noteUrlTransform}>
        {body}
      </Markdown>
    </div>
  );

  return (
    <div className="notes-editor">
      {mode !== "reading" && (
        <div className="notes-format">
          <button className="notes-format-tool" type="button" title={FIND} aria-label={FIND} onClick={openFind}>
            <Icon name="search-01" size="sm" />
          </button>
          {canDrive &&
            TOOLS.map((tool) => (
              <button
                key={tool.format}
                className="notes-format-tool"
                type="button"
                title={tool.label}
                aria-label={tool.label}
                onClick={() => format(tool.format)}
              >
                {tool.glyph}
              </button>
            ))}
          {canDrive && (
            <>
              <button
                className="notes-format-tool"
                type="button"
                title={ATTACH_LABEL}
                aria-label={ATTACH_LABEL}
                onClick={() => file.current?.click()}
              >
                <Icon name="attachment-01" size="sm" />
              </button>
              <input
                ref={file}
                className="hidden-input"
                type="file"
                aria-label={ATTACH_LABEL}
                onChange={(event) => {
                  void attach(event.target.files?.[0]);
                  event.target.value = "";
                }}
              />
            </>
          )}
        </div>
      )}
      {findOpen && mode !== "reading" && (
        <div className="notes-find">
          <input
            className="notes-find-input"
            value={findQuery}
            placeholder={FIND_PLACEHOLDER}
            aria-label={FIND_PLACEHOLDER}
            autoFocus
            onChange={(event) => {
              setFindQuery(event.target.value);
              setFindAt(0);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault();
                closeFind();
              } else if (event.key === "Enter") {
                event.preventDefault();
                seek(event.shiftKey ? -1 : 1);
              }
            }}
          />
          <span className="notes-find-count">
            {matches.length === 0 ? NO_MATCHES : `${shownMatch + 1} of ${matches.length}`}
          </span>
          <button
            className="round notes-tool"
            type="button"
            title={PREVIOUS}
            aria-label={PREVIOUS}
            disabled={matches.length === 0}
            onClick={() => seek(-1)}
          >
            <Icon name="arrow-up-01" size="sm" />
          </button>
          <button
            className="round notes-tool"
            type="button"
            title={NEXT}
            aria-label={NEXT}
            disabled={matches.length === 0}
            onClick={() => seek(1)}
          >
            <Icon name="arrow-down-01" size="sm" />
          </button>
          <button className="round notes-tool" type="button" title={CLOSE_FIND} aria-label={CLOSE_FIND} onClick={closeFind}>
            <Icon name="cancel-01" size="sm" />
          </button>
        </div>
      )}
      {uploadError && mode !== "reading" && <p className="notes-error">{uploadError}</p>}
      {mode === "reading" && reading}
      {mode === "source" && source}
      {mode === "split" && (
        <div className="notes-split">
          {source}
          <div className="notes-split-rule" />
          {reading}
        </div>
      )}
    </div>
  );
}
