import { useEffect, useRef, useState } from "react";
import type { ConnectionStatus } from "../../runtime/client";
import { forgetPairing, redeemPairingCode } from "../../runtime/http";
import { pairingCodeFromHash } from "../shell/address";
import { Icon } from "../primitives/Icon";
import {
  CLEAR_ACTION,
  CODE_HINT,
  CODE_LABEL,
  CODE_PLACEHOLDER,
  FORGETTING_ACTION,
  FORGET_ACTION,
  PAIRING_ACCESS_DETAIL,
  PAIRING_ACCESS_TITLE,
  PAIRING_ACTION,
  PAIRING_CODE_LENGTH,
  PAIRING_HINT,
  PAIRING_PERMISSIONS,
  PAIRING_TITLE,
  PAIR_ACTION,
  RETRY_ACTION,
  canForget,
  codeComplete,
  connectionRole,
  normalizeCode,
  pairingNote,
  pairingStatus,
} from "./pairingState";

const DEVICE_LENGTH = 60;
const FALLBACK_DEVICE = "Browser";
const PHONE_AGENT = /iPhone|Android/;
const CODE_FIELD = "pairing-code";
const CODE_HINT_ID = "pairing-code-hint";
const RETRY_TICK_MS = 1000;

function deviceName(): string {
  const agent = navigator.userAgent;
  const phone = PHONE_AGENT.exec(agent)?.[0];
  return (phone ? `${phone} browser` : agent).slice(0, DEVICE_LENGTH) || FALLBACK_DEVICE;
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function Pairing({ status, paired = true }: { status: ConnectionStatus; paired?: boolean }) {
  const [code, setCode] = useState(() => normalizeCode(pairingCodeFromHash(location.hash) ?? ""));
  const [problem, setProblem] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [forgetting, setForgetting] = useState(false);
  const [retryElapsed, setRetryElapsed] = useState(0);
  const autoPaired = useRef(false);
  const field = useRef<HTMLInputElement>(null);
  const connection = pairingStatus(status, problem, retryElapsed, paired);
  const retryInMs = status.status === "waiting" ? status.retryInMs : undefined;

  useEffect(() => {
    setRetryElapsed(0);
    if (retryInMs === undefined) return;
    const started = Date.now();
    const timer = setInterval(() => setRetryElapsed(Date.now() - started), RETRY_TICK_MS);
    return () => clearInterval(timer);
  }, [retryInMs]);

  async function pair(entered: string) {
    const normalized = normalizeCode(entered);
    if (busy || !codeComplete(normalized)) return;
    setBusy(true);
    try {
      await redeemPairingCode(normalized, deviceName());
      history.replaceState(null, "", location.pathname);
      location.reload();
    } catch (error) {
      setProblem(messageOf(error));
      setBusy(false);
    }
  }

  async function forget() {
    if (busy || forgetting) return;
    setForgetting(true);
    try {
      await forgetPairing();
      history.replaceState(null, "", location.pathname);
      location.reload();
    } catch (error) {
      setProblem(messageOf(error));
      setForgetting(false);
    }
  }

  function clear() {
    setCode("");
    setProblem(undefined);
    field.current?.focus();
  }

  useEffect(() => {
    if (autoPaired.current) return;
    autoPaired.current = true;
    const linked = normalizeCode(pairingCodeFromHash(location.hash) ?? "");
    if (codeComplete(linked)) void pair(linked);
  }, []);

  return (
    <main className="pairing-screen">
      <form
        className="pairing"
        aria-busy={busy || forgetting}
        onSubmit={(event) => {
          event.preventDefault();
          void pair(code);
        }}
      >
        <header className="pairing-head">
          <Icon name="plug-socket" size="md" tone="muted" />
          <div className="pairing-copy">
            <h1 className="pairing-title">{PAIRING_TITLE}</h1>
            <p className="pairing-hint">{PAIRING_HINT}</p>
          </div>
        </header>
        <div className="pairing-status">
          <span className={`status-pill ${connection.tone}`} role="status" aria-live="polite">
            <span className="status-dot" />
            <span>{connection.label}</span>
          </span>
          {connection.detail && (
            <p className={`pairing-detail ${connection.tone}`} role={connectionRole(connection)}>
              {connection.detail}
            </p>
          )}
        </div>
        <p className="pairing-note" role="status" aria-live="polite">
          {pairingNote(status, paired)}
        </p>
        <label className="pairing-field" htmlFor={CODE_FIELD}>
          <span className="pairing-label">{CODE_LABEL}</span>
          <input
            ref={field}
            id={CODE_FIELD}
            className="pairing-code"
            value={code}
            onChange={(event) => {
              setCode(normalizeCode(event.target.value));
              setProblem(undefined);
            }}
            placeholder={CODE_PLACEHOLDER}
            maxLength={PAIRING_CODE_LENGTH}
            autoFocus
            autoComplete="one-time-code"
            autoCapitalize="characters"
            autoCorrect="off"
            spellCheck={false}
            enterKeyHint="go"
            inputMode="text"
            aria-invalid={problem !== undefined}
            aria-describedby={CODE_HINT_ID}
          />
        </label>
        <div className="pairing-actions">
          <button
            className="button primary pairing-submit"
            type="submit"
            disabled={busy || forgetting || !codeComplete(code)}
          >
            {busy ? PAIRING_ACTION : problem ? RETRY_ACTION : PAIR_ACTION}
          </button>
          {code.length > 0 && (
            <button className="button pairing-secondary" type="button" onClick={clear} disabled={busy}>
              {CLEAR_ACTION}
            </button>
          )}
          {paired && canForget(status) && (
            <button
              className="button pairing-secondary"
              type="button"
              onClick={() => void forget()}
              disabled={busy || forgetting}
            >
              {forgetting ? FORGETTING_ACTION : FORGET_ACTION}
            </button>
          )}
        </div>
        <p id={CODE_HINT_ID} className="pairing-code-hint">
          {CODE_HINT}
        </p>
        <section className="pairing-access" aria-labelledby="pairing-access-title">
          <h2 id="pairing-access-title" className="pairing-access-title">
            {PAIRING_ACCESS_TITLE}
          </h2>
          <p className="pairing-access-detail">{PAIRING_ACCESS_DETAIL}</p>
          <div className="pairing-access-list">
            {PAIRING_PERMISSIONS.map((permission) => (
              <span key={permission} className="pairing-chip">
                {permission}
              </span>
            ))}
          </div>
        </section>
      </form>
    </main>
  );
}
