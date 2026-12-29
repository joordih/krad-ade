import type { Prompt } from "../../../protocol/Prompt";

interface QueuedPromptsProps {
  queued: readonly Prompt[];
  onSendNow: ((index: number) => void) | undefined;
  onCancel: (index: number) => void;
}

export function QueuedPrompts({ queued, onSendNow, onCancel }: QueuedPromptsProps) {
  if (queued.length === 0) return null;
  return (
    <div className="dock-strip queued">
      {queued.map((prompt, index) => (
        <div className="queued-row" key={`${index}/${prompt.text}`}>
          <span className="queued-text">{prompt.text}</span>
          <span className="queued-meta">
            <span>Queued</span>
            {onSendNow && (
              <button className="link" onClick={() => onSendNow(index)} title="Send this prompt without waiting for the turn to end">
                Send now
              </button>
            )}
            <button className="link" onClick={() => onCancel(index)} title="Remove this queued prompt">
              Cancel
            </button>
          </span>
        </div>
      ))}
    </div>
  );
}
