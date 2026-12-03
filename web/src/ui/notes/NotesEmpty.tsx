export function NotesEmpty({
  title,
  text,
  action,
  onAction,
  wide = false,
}: {
  title: string;
  text: string;
  action?: string;
  onAction?: () => void;
  wide?: boolean;
}) {
  return (
    <div className="notes-blank">
      <div className="notes-blank-card">
        {wide ? <h2>{title}</h2> : <h3>{title}</h3>}
        <p className="detail">{text}</p>
        {action && onAction && (
          <button className="button primary" type="button" onClick={onAction}>
            {action}
          </button>
        )}
      </div>
    </div>
  );
}
