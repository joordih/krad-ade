import { useState } from "react";
import type { CodeHost } from "../../protocol/CodeHost";
import type { GitlabSignIn } from "../../protocol/GitlabSignIn";
import type { LoginState } from "../../protocol/LoginState";
import type { Settings } from "../../protocol/Settings";
import {
  codeHostCancelCommand,
  codeHostCheckCommand,
  codeHostSignInCommand,
  codeHostSignOutCommand,
} from "../../state/commands/settings";
import {
  cloudRunners,
  lingerWarning,
  loginsSummary,
  runnerLabel,
  runnerName,
  runnerNameError,
  runnerState,
  sshDestinationError,
  withRunnerAdded,
  withRunnerOfflineWebhooks,
  withRunnerRemoved,
} from "../../state/cloudRunners";
import { gitlabOf } from "../../state/settings";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { sendCommand } from "../primitives/send";
import { SelectRow, SettingsCard, SettingsRow, TextRow, ToggleRow } from "./SettingsControls";

const SIGN_IN_STATUS: Record<LoginState["login"], string> = {
  checking: "Checking…",
  signed_out: "Not signed in",
  signed_in: "Signed in",
  waiting_for_browser: "Waiting for the browser",
  waiting_for_code: "Waiting for a code",
};

const SIGN_IN_METHODS = [
  { value: "browser", label: "Browser (PKCE)" },
  { value: "device_code", label: "Device code" },
] as const;

type Props = {
  part: "code-hosts" | "cloud-runners";
  store: AppStore;
  state: AppState;
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
  onOpenCloud: () => void;
  onOpenReview: () => void;
};

function loginDetail(state: LoginState | undefined): string {
  if (!state) return "Not checked";
  if (state.login === "signed_in") return `Signed in${state.username ? ` as ${state.username}` : ""} · ${state.place}`;
  if (state.login === "waiting_for_browser") return `Approve the sign-in in the browser: ${state.page}`;
  if (state.login === "waiting_for_code") return `Enter the code ${state.user_code} at ${state.page}`;
  return SIGN_IN_STATUS[state.login];
}

export function CodeHostsRunnersSection({
  part,
  store,
  state,
  settings,
  onChange,
  onOpenCloud,
  onOpenReview,
}: Props) {
  const view = state.views[LOCAL];
  const logins = view?.logins ?? {};
  const gitlab = gitlabOf(settings);
  const [runner, setRunner] = useState({ name: "", destination: "" });
  const [error, setError] = useState<string>();

  function hostActions(host: CodeHost, login: LoginState | undefined) {
    const label = host === "Github" ? "GitHub" : "GitLab";
    return (
      <SettingsCard key={host} title={label} hint="Tokens live in the system keyring or the config folder, never in this page.">
        <SettingsRow label="Status">
          <span className="settings-note">{loginDetail(login)}</span>
        </SettingsRow>
        <SettingsRow label="Sign-in">
          <div className="settings-actions">
            <button className="button" type="button" onClick={() => sendCommand(store, LOCAL, codeHostCheckCommand(host))}>
              Check again
            </button>
            <button
              className="button primary"
              type="button"
              onClick={() =>
                sendCommand(
                  store,
                  LOCAL,
                  host === "Github"
                    ? codeHostSignInCommand({ with: "github_device" })
                    : codeHostSignInCommand({ with: "gitlab", method: gitlab.sign_in }),
                )
              }
            >
              Sign in
            </button>
            <button
              className="button"
              type="button"
              disabled={login?.login !== "waiting_for_browser" && login?.login !== "waiting_for_code"}
              onClick={() => sendCommand(store, LOCAL, codeHostCancelCommand(host))}
            >
              Cancel
            </button>
            <button
              className="button"
              type="button"
              disabled={login?.login !== "signed_in"}
              onClick={() => sendCommand(store, LOCAL, codeHostSignOutCommand(host))}
            >
              Disconnect
            </button>
          </div>
        </SettingsRow>
      </SettingsCard>
    );
  }

  if (part === "code-hosts") {
    return (
      <>
        {hostActions("Github", logins.Github)}
        {hostActions("Gitlab", logins.Gitlab)}
        <SettingsCard title="GitLab application" hint="Create an OAuth application in GitLab and paste its application id here.">
          <TextRow label="Host" value={gitlab.host} placeholder="https://gitlab.com" onChange={(host) => onChange({ gitlab: { ...gitlab, host } })} />
          <TextRow
            label="Application id"
            value={gitlab.client_id}
            placeholder="Application id"
            onChange={(client_id) => onChange({ gitlab: { ...gitlab, client_id } })}
          />
          <SelectRow
            label="Sign-in method"
            value={gitlab.sign_in}
            options={SIGN_IN_METHODS}
            onChange={(sign_in) => onChange({ gitlab: { ...gitlab, sign_in: sign_in as GitlabSignIn } })}
          />
        </SettingsCard>
        <SettingsRow label="Merge requests">
          <button className="button" type="button" onClick={onOpenReview}>
            Open Review
          </button>
        </SettingsRow>
      </>
    );
  }

  const runners = cloudRunners(settings);
  const shown = view?.snapshot?.runners.shown ?? [];
  const logs = view?.snapshot?.runners.logins ?? [];

  function addRunner(): void {
    const nameProblem = runnerNameError(runner.name);
    const destinationProblem = sshDestinationError(runner.destination);
    const problem = nameProblem ?? destinationProblem;
    setError(problem);
    if (problem) return;
    onChange(withRunnerAdded(settings, runner.name, runner.destination));
    setRunner({ name: "", destination: "" });
  }

  return (
    <>
      <SettingsCard title="Cloud runners" hint="A runner is a remote computer that hosts cloud sessions over SSH.">
        {runners.map((known) => {
          const runnerView = runnerState(shown, known.id);
          const warning = lingerWarning(runnerView);
          const login = logs.find((entry) => entry.runner === known.id);
          return (
            <SettingsRow key={known.id} label={runnerName(settings, known.id)} hint={`${runnerLabel(runnerView)} · ${known.destination}`}>
              <div className="settings-runner">
                {login ? <span className="settings-note">{loginsSummary(login.logins)}</span> : null}
                {warning ? <span className="settings-note settings-warning">{warning}</span> : null}
                <ToggleRow
                  label="Offline webhooks"
                  hint="The runner sends agent events while no app is connected."
                  checked={known.offline_webhooks === "send"}
                  onChange={(send) => onChange(withRunnerOfflineWebhooks(settings, known.id, send))}
                />
                <div className="settings-actions">
                  <button
                    className="button"
                    type="button"
                    onClick={() => sendCommand(store, LOCAL, { area: "runner", verb: "reconnect", runner: known.id })}
                  >
                    Reconnect
                  </button>
                  <button
                    className="button"
                    type="button"
                    onClick={() => {
                      onChange(withRunnerRemoved(settings, known.id));
                      sendCommand(store, LOCAL, { area: "runner", verb: "remove", runner: known.id });
                    }}
                  >
                    Remove
                  </button>
                </div>
              </div>
            </SettingsRow>
          );
        })}
        {runners.length === 0 ? <p className="settings-note">No cloud runners yet.</p> : null}
      </SettingsCard>
      <SettingsCard title="Add runner">
        <TextRow label="Name" value={runner.name} onChange={(name) => setRunner({ ...runner, name })} placeholder="Build box" />
        <TextRow
          label="SSH destination"
          hint="user@host or an SSH config alias, optionally with a port."
          value={runner.destination}
          onChange={(destination) => setRunner({ ...runner, destination })}
          placeholder="me@build.example"
        />
        {error ? <p className="settings-error">{error}</p> : null}
        <SettingsRow label="Add">
          <button className="button primary" type="button" onClick={addRunner}>
            Add runner
          </button>
        </SettingsRow>
      </SettingsCard>
      <SettingsRow label="Cloud sessions">
        <button className="button" type="button" onClick={onOpenCloud}>
          Open Cloud
        </button>
      </SettingsRow>
    </>
  );
}
