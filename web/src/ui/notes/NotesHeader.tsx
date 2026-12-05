import { Icon } from "../primitives/Icon";

export type NotesPanel = "vault" | "note" | "inspector";

const TITLE = "Notes";
const CLOSE = "Close Notes";
const MOBILE_PANELS: ReadonlyArray<{ panel: NotesPanel; label: string; icon: string }> = [
  { panel: "vault", label: "Notes", icon: "book-open-01" },
  { panel: "note", label: "Note", icon: "note-01" },
  { panel: "inspector", label: "Inspector", icon: "layers-01" },
];

export function NotesHeader({
  groupName,
  panel,
  onPanel,
  onClose,
}: {
  groupName: string;
  panel: NotesPanel;
  onPanel: (panel: NotesPanel) => void;
  onClose: () => void;
}) {
  return (
    <header className="notes-top">
      <span className="notes-heading">
        <h2>{TITLE}</h2>
        <span className="notes-subtitle" title={groupName}>
          {groupName}
        </span>
      </span>
      <div className="notes-mobile-switch">
        {MOBILE_PANELS.map((item) => (
          <button
            key={item.panel}
            className={`notes-mobile-tab${panel === item.panel ? " active" : ""}`}
            type="button"
            aria-pressed={panel === item.panel}
            onClick={() => onPanel(item.panel)}
          >
            <Icon name={item.icon} size="sm" />
            {item.label}
          </button>
        ))}
      </div>
      <button className="round notes-close" type="button" title={CLOSE} aria-label={CLOSE} onClick={onClose}>
        <Icon name="cancel-01" size="sm" />
      </button>
    </header>
  );
}
