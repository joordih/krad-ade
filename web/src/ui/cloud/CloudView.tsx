import { useEffect, useState } from "react";
import type { AgentRef } from "../../protocol/AgentRef";
import { cloudSessions, type CloudSession } from "../../state/cloud";
import {
  cloudRunners,
  runnerName,
  runnerNameError,
  runnerState,
  sshDestinationError,
  withRunnerAdded,
} from "../../state/cloudRunners";
import { ensureRunnerCommand } from "../../state/commands/cloud";
import { saveSettingsCommand } from "../../state/commands/settings";
import { LOCAL, runnerKey, type AppState, type AppStore } from "../../state/store";
import { pushToast } from "../../state/toasts";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { RunnerCard } from "./RunnerCard";

const TITLE = "Cloud";
const HINT = "Cloud sessions run on a Linux host and keep going while this computer sleeps or is closed.";
const RUNNERS = "Cloud runners";
const RUNNERS_HINT = "Linux hosts, x86_64 or aarch64, reached over SSH. Cloud sessions run there and keep going while this computer sleeps or is closed.";
const NO_RUNNERS = "No cloud runners yet.";
const NO_RUNNERS_DETAIL = "Add one here, then it installs the runner over SSH the first time it connects.";
const RUNNERS_NOTE =
  "The app copies its host program to ~/.krad-ade on the runner, installs a user service named krad-cloud-runner and pairs with it. The pairing token is kept in the system keyring, or in the config folder readable only by you, and reaches the runner only through the SSH connection, never on a command line. Removing a runner stops and removes that service and its pairing; the clones on the host stay.";
const ADD = "Add cloud runner";
const ADD_TITLE = "Add a cloud runner";
const ADD_HINT = "Its name is only for this app. The destination follows your SSH config, the same way ssh does.";
const NAME = "Name";
const NAME_PLACEHOLDER = "Build box";
const DESTINATION = "SSH destination";
const DESTINATION_PLACEHOLDER = "user@host, host:port or an alias from ~/.ssh/config";
const ADD_CONFIRM = "Add";
const CANCEL = "Cancel";
const ADDED = "Cloud runner added";
const SESSIONS = "Cloud sessions";
const NO_SESSIONS = "No cloud session is running yet.";
const NO_SESSIONS_DETAIL = "Open a session in a group, or send one there from its menu.";
const BACK = "Back to sessions";
const IDLE = "Idle";
const DONE = "Done";

const STATE_LABEL: Record<CloudSession["state"], string> = {
  Idle: "Idle",
  Working: "Working",
  WaitingForInput: "Waiting for you",
  Done: "Done",
};

export function CloudView({
  store,
  state,
  wide,
  onClose,
  onOpen,
  onHelperTerminal,
}: {
  store: AppStore;
  state: AppState;
  wide: boolean;
  onClose: () => void;
  onOpen: (session: CloudSession) => void;
  onHelperTerminal: (label: string, focus?: boolean) => AgentRef | undefined;
}) {
  const settings = state.views[LOCAL]?.snapshot?.settings;
  const runners = cloudRunners(settings);
  const logins = state.views[LOCAL]?.snapshot?.runners.logins ?? [];
  const sessions = cloudSessions(state.views);
  const canAdmin = store.client(LOCAL)?.permissions?.includes("admin") ?? false;
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState("");
  const [destination, setDestination] = useState("");
  const [errors, setErrors] = useState<{ name?: string; destination?: string }>({});
  const runnerIds = runners.map((runner) => runner.id).join(",");

  useEffect(() => {
    if (!canAdmin) return;
    const shown = state.views[LOCAL]?.snapshot?.runners.shown ?? [];
    for (const runner of runners) {
      const known = runnerState(shown, runner.id);
      if (!known || known.state === "not_connected") sendCommand(store, LOCAL, ensureRunnerCommand(runner.id));
    }
  }, [canAdmin, runnerIds, store]);

  function add() {
    if (!settings) return;
    const nameProblem = runnerNameError(name);
    const destinationProblem = sshDestinationError(destination);
    setErrors({ name: nameProblem, destination: destinationProblem });
    if (nameProblem || destinationProblem) return;
    const next = withRunnerAdded(settings, name, destination);
    const added = next.cloud?.runners?.at(-1)?.id;
    sendCommand(store, LOCAL, saveSettingsCommand(next));
    if (added !== undefined) sendCommand(store, LOCAL, ensureRunnerCommand(added));
    pushToast({ level: "success", text: ADDED });
    setAdding(false);
    setName("");
    setDestination("");
  }

  return (
    <main className="main cloud-main">
      <div className="cloud-scroll">
        <div className="cloud-frame">
          <header className="cloud-head">
            {!wide && (
              <button className="cloud-back" type="button" onClick={onClose}>
                <Icon name="arrow-left-01" size="sm" />
                {BACK}
              </button>
            )}
            <div>
              <h1>{TITLE}</h1>
              <p>{HINT}</p>
            </div>
          </header>
          <section className="cloud-section">
            <div className="cloud-section-head">
              <div>
                <h2>{RUNNERS}</h2>
                <p>{RUNNERS_HINT}</p>
              </div>
              {canAdmin && (
                <button className="cloud-button primary" type="button" onClick={() => setAdding((open) => !open)}>
                  <Icon name="add-01" size="sm" />
                  {ADD}
                </button>
              )}
            </div>
            {adding && canAdmin && (
              <div className="cloud-add-form">
                <h3>{ADD_TITLE}</h3>
                <p>{ADD_HINT}</p>
                <label className="cloud-field">
                  <span>{NAME}</span>
                  <input
                    className="cloud-input"
                    value={name}
                    placeholder={NAME_PLACEHOLDER}
                    onChange={(event) => setName(event.target.value)}
                  />
                </label>
                {errors.name && <p className="cloud-error">{errors.name}</p>}
                <label className="cloud-field">
                  <span>{DESTINATION}</span>
                  <input
                    className="cloud-input"
                    value={destination}
                    placeholder={DESTINATION_PLACEHOLDER}
                    onChange={(event) => setDestination(event.target.value)}
                  />
                </label>
                {errors.destination && <p className="cloud-error">{errors.destination}</p>}
                <div className="cloud-add-actions">
                  <button className="cloud-button" type="button" onClick={() => setAdding(false)}>
                    {CANCEL}
                  </button>
                  <button className="cloud-button primary" type="button" onClick={add}>
                    {ADD_CONFIRM}
                  </button>
                </div>
              </div>
            )}
            {runners.length === 0 ? (
              <div className="cloud-empty">
                <strong>{NO_RUNNERS}</strong>
                <span>{NO_RUNNERS_DETAIL}</span>
              </div>
            ) : (
              runners.map((runner) => (
                <RunnerCard
                  key={runner.id}
                  store={store}
                  runner={runner}
                  settings={settings}
                  view={state.views[runnerKey(runner.id)]}
                  logins={logins.find((known) => known.runner === runner.id)}
                  canAdmin={canAdmin}
                  onHelperTerminal={onHelperTerminal}
                />
              ))
            )}
            <p className="cloud-note">{RUNNERS_NOTE}</p>
          </section>
          <section className="cloud-section">
            <div className="cloud-section-head">
              <div>
                <h2>{SESSIONS}</h2>
                <p>{sessionsDescription(sessions)}</p>
              </div>
            </div>
            {sessions.length === 0 ? (
              <div className="cloud-empty">
                <strong>{NO_SESSIONS}</strong>
                <span>{NO_SESSIONS_DETAIL}</span>
              </div>
            ) : (
              <div className="cloud-session-list">
                {sessions.map((session) => (
                  <button
                    key={`${session.runtime}/${session.hosted.environment}/${session.hosted.session}`}
                    className="cloud-session"
                    type="button"
                    onClick={() => onOpen(session)}
                  >
                    <Icon name="cloud" size="sm" />
                    <span className="cloud-session-text">
                      <span className="cloud-session-name">{session.hosted.name}</span>
                      <span className="cloud-session-detail">
                        {`${runnerName(settings, session.runner)} · ${session.hosted.branch}`}
                      </span>
                    </span>
                    {session.state !== IDLE && session.state !== DONE && (
                      <span className="cloud-session-state">{STATE_LABEL[session.state]}</span>
                    )}
                    <Icon name="square-arrow-up-right" size="sm" tone="muted" />
                  </button>
                ))}
              </div>
            )}
          </section>
        </div>
      </div>
    </main>
  );
}

function sessionsDescription(sessions: readonly CloudSession[]): string {
  if (sessions.length === 0) return NO_SESSIONS_DETAIL;
  return sessions.length === 1 ? "1 session is running on a cloud runner." : `${sessions.length} sessions are running on cloud runners.`;
}
