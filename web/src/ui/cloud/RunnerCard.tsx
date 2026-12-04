import { useState } from "react";
import type { AgentRef } from "../../protocol/AgentRef";
import type { CloudRunner } from "../../protocol/CloudRunner";
import type { RunnerCli } from "../../protocol/RunnerCli";
import type { RunnerLogins } from "../../protocol/RunnerLogins";
import type { Settings } from "../../protocol/Settings";
import {
  checkRunnerLoginsCommand,
  ensureRunnerCommand,
  forgetClaudeTokenCommand,
  keepClaudeTokenCommand,
  openClaudeSetupCommand,
  openRunnerSignInCommand,
  reconnectRunnerCommand,
  removeRunnerCommand,
} from "../../state/commands/cloud";
import { saveSettingsCommand } from "../../state/commands/settings";
import type { CloudViewState } from "../../state/cloud";
import {
  claudeTokenError,
  cliLabel,
  lingerWarning,
  loginsSummary,
  runnerHasClaudeToken,
  runnerLabel,
  runnerLogins,
  runnerName,
  runnerReach,
  runnerState,
  withRunnerOfflineWebhooks,
  withRunnerRemoved,
} from "../../state/cloudRunners";
import { RUNNER_NOT_READY } from "../../state/cloudNews";
import { confirmDialog } from "../../state/dialogs";
import type { AppStore } from "../../state/store";
import { LOCAL } from "../../state/store";
import { pushToast } from "../../state/toasts";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";

const SIGN_INS = "Sign-ins on the runner";
const CHECK_AGAIN = "Check again";
const LONG_TOKEN = "Long-lived Claude Code token";
const TOKEN_KEPT = "Kept in this computer's keyring; new Claude Code chats on this runner use it instead of the runner's own sign-in";
const TOKEN_ABSENT = "Claude Code uses the runner's own sign-in";
const USE_TOKEN = "Use a long-lived token";
const FORGET_TOKEN = "Forget token";
const KEEP_TOKEN = "Keep token";
const CANCEL = "Cancel";
const TOKEN_PLACEHOLDER = "Paste the token claude setup-token printed";
const TOKEN_HINT =
  "A terminal runs claude setup-token on this computer. Approve it in the browser, then paste the token it prints. It reaches the runner only on the standard input of each chat, never on a command line.";
const OFFLINE_WEBHOOKS = "Send webhooks while the app is closed";
const OFFLINE_WEBHOOKS_DETAIL =
  "The runner keeps a copy of the webhooks that want agent events, with their secrets, in a file only you can read, and sends those events itself while no app is connected.";
const OFFLINE_OFF = "Off";
const OFFLINE_SEND = "Send";
const RECONNECT = "Reconnect";
const REMOVE = "Remove";
const REMOVE_QUESTION = "Remove this cloud runner?";
const REMOVE_DETAIL = "Its service and pairing are removed from the host. Clones already on it stay.";
const REMOVE_LABEL = "Remove";

export function RunnerCard({
  store,
  runner,
  settings,
  view,
  logins,
  canAdmin,
  onHelperTerminal,
}: {
  store: AppStore;
  runner: CloudRunner;
  settings: Settings | undefined;
  view: CloudViewState | undefined;
  logins: RunnerLogins | undefined;
  canAdmin: boolean;
  onHelperTerminal: (label: string, focus?: boolean) => AgentRef | undefined;
}) {
  const [editingToken, setEditingToken] = useState(false);
  const [token, setToken] = useState("");
  const [error, setError] = useState<string>();
  const name = runnerName(settings, runner.id);
  const shown = view?.snapshot?.runners.shown;
  const state = runnerState(shown ?? [], runner.id);
  const warning = lingerWarning(state);
  const knownLogins = runnerLogins(logins);
  const summary = loginsSummary(knownLogins);
  const missing = knownLogins.filter((known) => known.login === "signed_out");
  const sending = runner.offline_webhooks === "send";

  function signIn(cli: RunnerCli) {
    if (state?.state !== "ready" && state?.state !== "update_pending") {
      sendCommand(store, LOCAL, ensureRunnerCommand(runner.id));
      pushToast({ level: "warning", text: RUNNER_NOT_READY });
      return;
    }
    const terminal = onHelperTerminal(`Sign in on ${name} · ${cliLabel(cli)}`);
    if (terminal) sendCommand(store, LOCAL, openRunnerSignInCommand(terminal, runner.id, cli));
  }

  function useToken() {
    const terminal = onHelperTerminal("Claude Code token", false);
    if (terminal) sendCommand(store, LOCAL, openClaudeSetupCommand(terminal));
    setEditingToken(true);
    setError(undefined);
  }

  function keepToken() {
    const problem = claudeTokenError(token);
    setError(problem);
    if (problem) return;
    const command = keepClaudeTokenCommand(runner.id, token);
    if (!command) return;
    sendCommand(store, LOCAL, command);
    setEditingToken(false);
    setToken("");
  }

  function toggleWebhooks() {
    if (!settings) return;
    sendCommand(store, LOCAL, saveSettingsCommand(withRunnerOfflineWebhooks(settings, runner.id, !sending)));
  }

  async function remove() {
    if (!settings) return;
    const confirmed = await confirmDialog({
      title: REMOVE_QUESTION,
      detail: REMOVE_DETAIL,
      confirmLabel: REMOVE_LABEL,
      cancelLabel: CANCEL,
      tone: "destructive",
    });
    if (!confirmed) return;
    sendCommand(store, LOCAL, saveSettingsCommand(withRunnerRemoved(settings, runner.id)));
    sendCommand(store, LOCAL, removeRunnerCommand(runner.id));
  }

  return (
    <article className="cloud-runner">
      <div className="cloud-runner-head">
        <span className="cloud-runner-icon">
          <Icon name="flow-connection" size="sm" />
        </span>
        <div className="cloud-runner-title">
          <h3>{name}</h3>
          <p className="cloud-runner-destination">
            {runner.destination} · {runnerReach(view)}
          </p>
        </div>
        {canAdmin && (
          <div className="cloud-runner-tools">
            <button className="cloud-button" type="button" onClick={() => sendCommand(store, LOCAL, reconnectRunnerCommand(runner.id))}>
              <Icon name="refresh" size="sm" />
              {RECONNECT}
            </button>
            <button className="cloud-button danger" type="button" onClick={remove}>
              <Icon name="cancel-01" size="sm" />
              {REMOVE}
            </button>
          </div>
        )}
      </div>
      <p className="cloud-runner-state">{runnerLabel(state)}</p>
      {warning && <p className="cloud-runner-warning">{warning}</p>}
      {knownLogins.length > 0 && (
        <div className="cloud-runner-row">
          <div className="cloud-runner-row-text">
            <strong>{SIGN_INS}</strong>
            <span>{summary}</span>
          </div>
          {canAdmin && (
            <div className="cloud-runner-actions">
              {missing.map((known) => (
                <button key={known.cli} className="cloud-button primary" type="button" onClick={() => signIn(known.cli)}>
                  {`Sign in to ${cliLabel(known.cli)}`}
                </button>
              ))}
              <button
                className="cloud-button"
                type="button"
                onClick={() => sendCommand(store, LOCAL, checkRunnerLoginsCommand(runner.id))}
              >
                {CHECK_AGAIN}
              </button>
            </div>
          )}
        </div>
      )}
      <div className="cloud-runner-row">
        <div className="cloud-runner-row-text">
          <strong>{LONG_TOKEN}</strong>
          <span>{runnerHasClaudeToken(logins) ? TOKEN_KEPT : TOKEN_ABSENT}</span>
        </div>
        {canAdmin && !editingToken && (
          <div className="cloud-runner-actions">
            {runnerHasClaudeToken(logins) ? (
              <button
                className="cloud-button danger"
                type="button"
                onClick={() => sendCommand(store, LOCAL, forgetClaudeTokenCommand(runner.id))}
              >
                {FORGET_TOKEN}
              </button>
            ) : (
              <button className="cloud-button" type="button" onClick={useToken}>
                {USE_TOKEN}
              </button>
            )}
          </div>
        )}
      </div>
      {editingToken && canAdmin && (
        <div className="cloud-token-form">
          <p>{TOKEN_HINT}</p>
          <input
            className="cloud-input"
            type="password"
            value={token}
            placeholder={TOKEN_PLACEHOLDER}
            aria-label={TOKEN_PLACEHOLDER}
            onChange={(event) => setToken(event.target.value)}
          />
          {error && <p className="cloud-error">{error}</p>}
          <div className="cloud-runner-actions">
            <button
              className="cloud-button"
              type="button"
              onClick={() => {
                setEditingToken(false);
                setError(undefined);
              }}
            >
              {CANCEL}
            </button>
            <button className="cloud-button primary" type="button" onClick={keepToken}>
              {KEEP_TOKEN}
            </button>
          </div>
        </div>
      )}
      <div className="cloud-runner-row">
        <div className="cloud-runner-row-text">
          <strong>{OFFLINE_WEBHOOKS}</strong>
          <span>{OFFLINE_WEBHOOKS_DETAIL}</span>
        </div>
        {canAdmin && (
          <div className="cloud-runner-actions">
            <button className="cloud-button" type="button" aria-pressed={sending} onClick={toggleWebhooks}>
              {sending ? OFFLINE_SEND : OFFLINE_OFF}
            </button>
          </div>
        )}
      </div>
    </article>
  );
}
