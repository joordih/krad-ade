import { Glyph, type GlyphName } from "../primitives/Glyph";

const TITLE = "What should we work on?";
const DETAIL = "Start a session in this workspace, or go back to one that is already running.";

export function Home({
  environment,
  onNewSession,
  onSearch,
  onSettings,
}: {
  environment: string | undefined;
  onNewSession: () => void;
  onSearch: () => void;
  onSettings: () => void;
}) {
  const cards: { glyph: GlyphName; label: string; detail: string; run: () => void }[] = [
    { glyph: "new-session", label: "New session", detail: environment ?? "", run: onNewSession },
    { glyph: "search", label: "Search sessions", detail: "Every workspace, chat and terminal", run: onSearch },
    { glyph: "settings", label: "Settings", detail: "Appearance, harnesses and cloud runners", run: onSettings },
  ];
  return (
    <div className="home">
      <div className="home-column">
        <h1 className="home-title">{TITLE}</h1>
        <p className="home-detail">{DETAIL}</p>
        {cards.map((card) => (
          <button key={card.label} className="home-card" type="button" onClick={card.run}>
            <span className="home-tile">
              <Glyph name={card.glyph} />
            </span>
            <span className="home-card-text">
              <span className="home-card-label">{card.label}</span>
              <span className="home-card-detail">{card.detail}</span>
            </span>
          </button>
        ))}
      </div>
    </div>
  );
}
