import { useState, type CSSProperties } from "react";
import {
  backlinks,
  noteName,
  outline,
  outgoing,
  vaultTags,
  type NoteDoc,
  type VaultIndex,
} from "../../state/notes";
import { Icon } from "../primitives/Icon";

type InspectorTab = "outline" | "links" | "backlinks" | "tags" | "info";

const TABS: ReadonlyArray<{ tab: InspectorTab; label: string; icon: string }> = [
  { tab: "outline", label: "Outline", icon: "layers-01" },
  { tab: "links", label: "Links", icon: "arrow-right-01" },
  { tab: "backlinks", label: "Backlinks", icon: "exchange-01" },
  { tab: "tags", label: "Tags", icon: "flag-02" },
  { tab: "info", label: "Properties", icon: "settings-02" },
];

export const INSPECTOR_EMPTY = "Open a note to see it here.";
const NO_HEADINGS = "This note has no headings.";
const NO_LINKS = "This note links nowhere yet.";
const NO_BACKLINKS = "No note links here yet.";
const NO_TAGS = "No tags in the vault.";
const NO_PROPERTIES = "This note has no properties.";
const NOTE_LABEL = "Title";

export function NoteInspector({
  note,
  index,
  tagFilter,
  onOpen,
  onHeading,
  onTag,
}: {
  note: NoteDoc | undefined;
  index: VaultIndex;
  tagFilter: string | undefined;
  onOpen: (path: string) => void;
  onHeading: (line: number) => void;
  onTag: (tag: string | undefined) => void;
}) {
  const [tab, setTab] = useState<InspectorTab>("outline");
  const headings = note ? outline(note.body) : [];
  const links = note ? outgoing(index, note.path) : [];
  const sources = note ? backlinks(index, note.path) : [];
  const tags = vaultTags(index);

  function body() {
    if (!note) return <p className="notes-empty-note">{INSPECTOR_EMPTY}</p>;
    if (tab === "outline") {
      if (headings.length === 0) return <p className="notes-empty-note">{NO_HEADINGS}</p>;
      return headings.map((heading) => (
        <button
          key={`${heading.line}-${heading.text}`}
          className={`notes-outline-row level-${heading.level}`}
          type="button"
          style={{ "--krad-notes-level": heading.level - 1 } as CSSProperties}
          onClick={() => onHeading(heading.line)}
        >
          {heading.text}
        </button>
      ));
    }
    if (tab === "links") {
      if (links.length === 0) return <p className="notes-empty-note">{NO_LINKS}</p>;
      return links.map((link, at) => (
        <button key={`${link.path}-${at}`} className="notes-link-row" type="button" onClick={() => onOpen(link.path)}>
          <span className="notes-link-title">{link.title}</span>
          {link.heading && <span className="notes-link-detail">{`#${link.heading}`}</span>}
          <span className="notes-link-line">{link.text}</span>
        </button>
      ));
    }
    if (tab === "backlinks") {
      if (sources.length === 0) return <p className="notes-empty-note">{NO_BACKLINKS}</p>;
      return sources.map((source, at) => (
        <button key={`${source.from}-${at}`} className="notes-link-row" type="button" onClick={() => onOpen(source.from)}>
          <span className="notes-link-title">{source.title}</span>
          <span className="notes-link-detail">{noteName(source.from)}</span>
          <span className="notes-link-line">{source.text}</span>
        </button>
      ));
    }
    if (tab === "tags") {
      if (tags.length === 0) return <p className="notes-empty-note">{NO_TAGS}</p>;
      return tags.map((tag) => (
        <button
          key={tag.tag}
          className={`notes-tag-row${tagFilter?.toLowerCase() === tag.tag.toLowerCase() ? " active" : ""}`}
          type="button"
          onClick={() => onTag(tagFilter?.toLowerCase() === tag.tag.toLowerCase() ? undefined : tag.tag)}
        >
          <span className="notes-tag-name">{`#${tag.tag}`}</span>
          <span className="notes-tag-count">{tag.count}</span>
        </button>
      ));
    }
    const properties = Object.entries(note.properties);
    return (
      <div className="notes-properties">
        {note.generated && <span className="notes-badge">Generated</span>}
        <span className="notes-property-line">
          <span className="notes-property-key">{NOTE_LABEL}</span>
          <span className="notes-property-value">{note.title}</span>
        </span>
        <span className="notes-property-line">
          <span className="notes-property-key">Path</span>
          <span className="notes-property-value">{note.path}</span>
        </span>
        {note.aliases.length > 0 && (
          <span className="notes-property-line">
            <span className="notes-property-key">Aliases</span>
            <span className="notes-property-value">{note.aliases.join(", ")}</span>
          </span>
        )}
        {properties.length === 0 && <p className="notes-empty-note">{NO_PROPERTIES}</p>}
        {properties.map(([key, value]) => (
          <span className="notes-property-line" key={key}>
            <span className="notes-property-key">{key}</span>
            <span className="notes-property-value">{value}</span>
          </span>
        ))}
      </div>
    );
  }

  return (
    <div className="notes-inspector">
      <div className="notes-inspector-tabs">
        {TABS.map((item) => (
          <button
            key={item.tab}
            className={`round notes-inspector-tab${tab === item.tab ? " active" : ""}`}
            type="button"
            title={item.label}
            aria-label={item.label}
            aria-pressed={tab === item.tab}
            onClick={() => setTab(item.tab)}
          >
            <Icon name={item.icon} size="sm" />
          </button>
        ))}
      </div>
      <span className="notes-label">{TABS.find((item) => item.tab === tab)?.label}</span>
      <div className="notes-inspector-body">{body()}</div>
    </div>
  );
}
