import type { ExtensionSource } from "../../protocol/ExtensionSource";
import type { Settings } from "../../protocol/Settings";
import type { VoiceModel } from "../../protocol/VoiceModel";
import { LOCAL, type AppState } from "../../state/store";
import { SelectRow, SettingsCard, SettingsRow, TextRow, ToggleRow } from "./SettingsControls";

const EXTENSIONS_UNAVAILABLE =
  "Extensions, toolchains and machine views run inside the Krad desktop app. You can review and change their settings here, and they apply when the runtime runs on a desktop.";
const VOICE_MODELS = [
  { value: "small", label: "Small · 190 MB" },
  { value: "large_turbo", label: "Large Turbo · 574 MB, more accurate" },
] as const;
const JAVA_ENGINES = [
  { value: "Jdtls", label: "JDTLS" },
  { value: "IntelliJ", label: "IntelliJ" },
] as const;
const ACTIVATION = [
  { value: "off", label: "Off" },
  { value: "on", label: "Activate in new terminals" },
] as const;
const UPDATES = [
  { value: "Automatic", label: "Automatic" },
  { value: "Manual", label: "Manual" },
] as const;

function sourceLabel(source: ExtensionSource): string {
  if ("git" in source) return source.git;
  if ("folder" in source) return source.folder;
  return `${source.pinned.url} @ ${source.pinned.commit.slice(0, 7)}`;
}

type Props = {
  state: AppState;
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
};

export function DesktopOnlySection({ state, settings, onChange }: Props) {
  const extensions = settings.extensions ?? [];
  const voice = settings.voice;
  const servers = state.views[LOCAL]?.snapshot?.language_servers ?? [];

  return (
    <>
      <div className="settings-unavailable" role="note">
        <strong>Desktop-only features</strong>
        <span>{EXTENSIONS_UNAVAILABLE}</span>
      </div>

      <SettingsCard title="Extensions" hint="Extensions add languages, and their own programs can add commands, views and tools. Installing, updating and removing extensions happens in the desktop app.">
        {extensions.map((extension) => (
          <SettingsRow key={extension.id} label={extension.id} hint={sourceLabel(extension.source)}>
            <button
              className={`button${extension.enabled ? " picked" : ""}`}
              type="button"
              aria-pressed={extension.enabled}
              onClick={() =>
                onChange({
                  extensions: extensions.map((known) =>
                    known.id === extension.id ? { ...known, enabled: !known.enabled } : known,
                  ),
                })
              }
            >
              {extension.enabled ? "Enabled" : "Disabled"}
            </button>
          </SettingsRow>
        ))}
        {extensions.length === 0 ? <p className="settings-note">No extensions yet.</p> : null}
        <p className="settings-note">Install, update and remove happen in the desktop app.</p>
      </SettingsCard>

      <SettingsCard title="Machine views" hint="Machine views show desktop apps and their windows. They need the Krad desktop app and are unavailable in this browser.">
        <p className="settings-note">No machine views in this browser.</p>
      </SettingsCard>

      <SettingsCard title="Server runtimes" hint="What language servers run on, such as Node.js. Installing a missing one or pointing to your own copy happens in the desktop app.">
        {servers.map((server) => (
          <SettingsRow key={`${server.environment}:${server.package}`} label={server.package} hint={server.root}>
            <span className="settings-note">
              {server.environment} · {String(server.state)}
            </span>
          </SettingsRow>
        ))}
        {servers.length === 0 ? <p className="settings-note">No language servers running.</p> : null}
      </SettingsCard>

      <SettingsCard title="Toolchains" hint="New terminals of a group run the activation of the toolchain the editor uses for the group's folder. A group can override this from its menu. Handoff needs the desktop app to run terminal programs.">
        <SelectRow
          label="Activation"
          value={settings.toolchain_activation ?? "off"}
          options={ACTIVATION}
          onChange={(value) => onChange({ toolchain_activation: value as Settings["toolchain_activation"] })}
        />
        <SelectRow
          label="Java engine"
          hint="IntelliJ support is unstable and may fall back to JDTLS."
          value={settings.java_engine ?? "Jdtls"}
          options={JAVA_ENGINES}
          onChange={(value) => onChange({ java_engine: value as Settings["java_engine"] })}
        />
      </SettingsCard>

      <SettingsCard title="Voice" hint="Dictation runs in this browser and uses the selected model.">
        <SelectRow
          label="Model"
          value={voice?.model ?? "small"}
          options={VOICE_MODELS}
          onChange={(model) => onChange({ voice: { ...voice, model: model as VoiceModel } })}
        />
        <TextRow
          label="Microphone"
          hint="Leave empty for the system default."
          value={voice?.microphone ?? ""}
          placeholder="System default"
          onChange={(microphone) =>
            onChange({ voice: { ...voice, model: voice?.model ?? "small", microphone: microphone.trim() === "" ? null : microphone } })
          }
        />
        <ToggleRow
          label="Voice settings available"
          hint="The browser may ask for microphone permission the first time you dictate."
          checked={voice !== undefined}
          onChange={(on) =>
            onChange({ voice: on ? { model: voice?.model ?? "small", microphone: voice?.microphone ?? null } : undefined })
          }
        />
      </SettingsCard>

      <SettingsCard title="App updates" hint="Automatic downloads new releases in the background; the desktop app applies them at restart.">
        <SelectRow
          label="Check for updates"
          value={settings.app_updates}
          options={UPDATES}
          onChange={(value) => onChange({ app_updates: value as Settings["app_updates"] })}
        />
      </SettingsCard>
    </>
  );
}
