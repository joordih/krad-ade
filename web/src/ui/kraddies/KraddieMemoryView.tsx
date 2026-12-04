import { useState } from "react";
import type { DigestBook } from "../../protocol/DigestBook";
import type { KraddieId } from "../../protocol/KraddieId";
import type { KraddieState } from "../../protocol/KraddieState";
import type { MemoryOwner } from "../../protocol/MemoryOwner";
import { confirmDialog } from "../../state/dialogs";
import {
  compassError,
  digestsOf,
  elapsedLabel,
  kraddieKey,
  kraddieStates,
  MAX_COMPASS_CHARS,
  MAX_MEMORY_LINE_CHARS,
  MAX_MEMORY_LINES,
  memoryLineError,
  memoryMeter,
  timeOf,
} from "../../state/kraddies";
import type { RuntimeView } from "../../state/runtimeView";
import { Icon } from "../primitives/Icon";

const COMPASS_TITLE = "Compass";
const COMPASS_NOTE = "Markdown that rides along with every run. Saved as compass.md in your config folder.";

export function KraddieMemoryView({
  kraddie,
  view,
  now,
  canDrive,
  onBack,
  onSetCompass,
  onRemember,
  onReviseMemory,
  onForgetMemory,
  onShare,
  onDigests,
  onReviseDigest,
  onForgetDigest,
}: {
  kraddie: KraddieState;
  view: RuntimeView;
  now: Date;
  canDrive: boolean;
  onBack: () => void;
  onSetCompass: (text: string) => void;
  onRemember: (text: string) => void;
  onReviseMemory: (index: number, was: string, text: string) => void;
  onForgetMemory: (index: number, text: string) => void;
  onShare: (from: KraddieId, on: boolean) => void;
  onDigests: (automatic: boolean) => void;
  onReviseDigest: (digest: number, text: string) => void;
  onForgetDigest: (digest: number) => void;
}) {
  const id = kraddieKey(kraddie);
  const owner: MemoryOwner = { kraddie: id };
  const lines = kraddie.mind.memory.lines;
  const settings = kraddie.kraddie.settings;
  const reads = settings?.reads ?? [];
  const digests = digestsOf(view, owner);
  const others = kraddieStates(view).filter((known) => kraddieKey(known) !== id);
  const [compass, setCompassText] = useState(kraddie.mind.compass);
  const [compassSaved, setCompassSaved] = useState(false);
  const [newLine, setNewLine] = useState("");
  const [error, setError] = useState<string>();
  const [editingLine, setEditingLine] = useState<{ index: number; text: string }>();
  const [editingDigest, setEditingDigest] = useState<{ id: number; text: string }>();

  function saveCompass() {
    const problem = compassError(compass);
    if (problem) {
      setError(problem);
      return;
    }
    setError(undefined);
    onSetCompass(compass);
    setCompassSaved(true);
  }

  function addLine() {
    const problem = memoryLineError(newLine, lines.length);
    if (problem) {
      setError(problem);
      return;
    }
    setError(undefined);
    onRemember(newLine.trim());
    setNewLine("");
  }

  function saveLine(index: number, was: string) {
    const text = editingLine?.text ?? "";
    const problem = memoryLineError(text, lines.length - 1);
    if (problem) {
      setError(problem);
      return;
    }
    setError(undefined);
    onReviseMemory(index, was, text.trim());
    setEditingLine(undefined);
  }

  async function forgetDigest(digest: number, title: string) {
    const ok = await confirmDialog({
      title: "Forget this digest?",
      detail: `"${title}" leaves ${kraddie.kraddie.name}'s memory for good.`,
      confirmLabel: "Forget",
      tone: "destructive",
    });
    if (ok) onForgetDigest(digest);
  }

  return (
    <section className="kraddie-memory">
      <button className="kraddie-back" onClick={onBack}>
        <Icon name="arrow-left-01" size="sm" /> All Kraddies
      </button>
      <header className="kraddies-head">
        <div className="kraddies-head-text">
          <h2>{kraddie.kraddie.name} · Memory</h2>
          <p>Its chats, what they left behind and whose memory it reads</p>
        </div>
      </header>

      <div className="kraddie-memory-grid">
        <article className="kraddie-memory-card">
          <header>
            <h3>{COMPASS_TITLE}</h3>
            <p>{COMPASS_NOTE}</p>
          </header>
          <textarea
            rows={10}
            value={compass}
            aria-label={COMPASS_TITLE}
            onChange={(event) => {
              setCompassText(event.target.value);
              setCompassSaved(false);
            }}
          />
          <div className="kraddie-memory-footer">
            <small>
              {compass.length} of {MAX_COMPASS_CHARS} characters
            </small>
            {compassSaved && <span className="kraddie-saved">Saved</span>}
            <button className="kraddie-button primary" disabled={!canDrive} onClick={saveCompass}>
              Save compass
            </button>
          </div>
        </article>

        <article className="kraddie-memory-card">
          <header>
            <h3>Keepsakes</h3>
            <p>Short notes it carries from run to run. It can tuck one away itself with krad kraddie remember.</p>
          </header>
          <div className="kraddie-meter" aria-hidden="true">
            <span style={{ width: `${Math.min(100, (lines.length / MAX_MEMORY_LINES) * 100)}%` }} />
          </div>
          <small>{memoryMeter(lines.length)}</small>
          <div className="kraddie-inline">
            <input
              value={newLine}
              maxLength={MAX_MEMORY_LINE_CHARS}
              placeholder="Something it should not forget"
              onChange={(event) => setNewLine(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Enter") addLine();
              }}
            />
            <button className="kraddie-icon-button primary" title="Keep this" disabled={!canDrive} onClick={addLine}>
              <Icon name="add-01" size="sm" />
            </button>
          </div>
          {lines.length === 0 ? (
            <p className="kraddie-empty-text">No keepsakes yet. Add the first one above.</p>
          ) : (
            <ul className="kraddie-keepsakes">
              {lines.map((line, index) => (
                <li key={`${index}/${line}`}>
                  {editingLine?.index === index ? (
                    <div className="kraddie-inline">
                      <input
                        value={editingLine.text}
                        maxLength={MAX_MEMORY_LINE_CHARS}
                        onChange={(event) => setEditingLine({ index, text: event.target.value })}
                      />
                      <button className="kraddie-button" onClick={() => setEditingLine(undefined)}>
                        Cancel
                      </button>
                      <button className="kraddie-button primary" onClick={() => saveLine(index, line)}>
                        Save
                      </button>
                    </div>
                  ) : (
                    <>
                      <span>{line}</span>
                      <button
                        className="kraddie-icon-button"
                        title="Edit"
                        disabled={!canDrive}
                        onClick={() => setEditingLine({ index, text: line })}
                      >
                        <Icon name="pencil-edit-01" size="sm" />
                      </button>
                      <button
                        className="kraddie-icon-button"
                        title="Let it go"
                        disabled={!canDrive}
                        onClick={() => onForgetMemory(index, line)}
                      >
                        <Icon name="minus-sign" size="sm" />
                      </button>
                    </>
                  )}
                </li>
              ))}
            </ul>
          )}
        </article>

        <article className="kraddie-memory-card">
          <header>
            <h3>Memory sharing</h3>
            <p>Whose memory it may read besides its own.</p>
          </header>
          <label className="kraddie-check">
            <input
              type="checkbox"
              checked={settings?.digests !== "off"}
              disabled={!canDrive}
              onChange={(event) => onDigests(event.target.checked)}
            />
            <span>Write chat digests automatically</span>
          </label>
          {others.length === 0 ? (
            <p className="kraddie-empty-text">No other Kraddie to read from yet.</p>
          ) : (
            <ul className="kraddie-sharing">
              {others.map((other) => {
                const otherId = kraddieKey(other);
                const on = reads.includes(otherId);
                return (
                  <li key={otherId}>
                    <span>{other.kraddie.name}</span>
                    <button
                      className={`kraddie-switch${on ? " on" : ""}`}
                      role="switch"
                      aria-checked={on}
                      aria-label={`Read ${other.kraddie.name}'s memory`}
                      disabled={!canDrive}
                      onClick={() => onShare(otherId, !on)}
                    >
                      <span />
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </article>

        <article className="kraddie-memory-card wide">
          <header>
            <h3>What its chats left behind</h3>
            <p>Digests it reads at the start of every chat.</p>
          </header>
          {digests.length === 0 ? (
            <p className="kraddie-empty-text">
              When one of its chats ends or goes quiet, the facts and decisions worth keeping land here.
            </p>
          ) : (
            <ul className="kraddie-digests">
              {[...digests].reverse().map((digest) => (
                <DigestCard
                  digest={digest}
                  now={now}
                  canDrive={canDrive}
                  editing={editingDigest?.id === digest.id ? editingDigest.text : undefined}
                  key={digest.id}
                  onEdit={() => setEditingDigest({ id: digest.id, text: digest.facts.join("\n") })}
                  onCancel={() => setEditingDigest(undefined)}
                  onText={(text) => setEditingDigest({ id: digest.id, text })}
                  onSave={(text) => {
                    onReviseDigest(digest.id, text);
                    setEditingDigest(undefined);
                  }}
                  onForget={() => void forgetDigest(digest.id, digest.chat.title)}
                />
              ))}
            </ul>
          )}
        </article>
      </div>
      {error !== undefined && <p className="kraddie-error">{error}</p>}
    </section>
  );
}

function DigestCard({
  digest,
  now,
  canDrive,
  editing,
  onEdit,
  onCancel,
  onText,
  onSave,
  onForget,
}: {
  digest: DigestBook[number];
  now: Date;
  canDrive: boolean;
  editing: string | undefined;
  onEdit: () => void;
  onCancel: () => void;
  onText: (text: string) => void;
  onSave: (text: string) => void;
  onForget: () => void;
}) {
  return (
    <li className="kraddie-digest">
      <header>
        <div>
          <strong>{digest.chat.title}</strong>
          <small>
            {elapsedLabel(timeOf(digest.written), now)} · {digest.facts.length} facts
          </small>
        </div>
        {editing === undefined && (
          <div className="kraddie-inline">
            <button className="kraddie-button" disabled={!canDrive} onClick={onEdit}>
              Edit
            </button>
            <button className="kraddie-button destructive" disabled={!canDrive} onClick={onForget}>
              Forget
            </button>
          </div>
        )}
      </header>
      {editing === undefined ? (
        <ul className="kraddie-facts-list">
          {digest.facts.map((fact, index) => (
            <li key={`${index}/${fact}`}>{fact}</li>
          ))}
        </ul>
      ) : (
        <>
          <textarea rows={6} value={editing} onChange={(event) => onText(event.target.value)} />
          <div className="kraddie-inline end">
            <button className="kraddie-button" onClick={onCancel}>
              Cancel
            </button>
            <button className="kraddie-button primary" onClick={() => onSave(editing)}>
              Keep
            </button>
          </div>
        </>
      )}
    </li>
  );
}
