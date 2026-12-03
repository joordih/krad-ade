import { useState } from "react";
import type { AgentPreset } from "../../protocol/AgentPreset";
import type { GatewayState } from "../../protocol/GatewayState";
import type { ModelId } from "../../protocol/ModelId";
import type { Settings } from "../../protocol/Settings";
import { gatewayCheckCommand, gatewayForgetKeyCommand, saveSettingsCommand } from "../../state/commands/settings";
import { chatHarnesses, harnessChoices, harnessLabel, NATIVE_HARNESSES } from "../../state/harnesses";
import { gatewayOf } from "../../state/settings";
import { LOCAL, type AppStore } from "../../state/store";
import { sendCommand } from "../primitives/send";
import { NumberRow, SelectRow, SettingsCard, SettingsRow, TextRow, ToggleRow } from "./SettingsControls";

const COMPOSER_HEIGHTS = [
  { value: "compact", label: "Compact" },
  { value: "normal", label: "Normal" },
  { value: "roomy", label: "Roomy" },
] as const;

type Props = {
  part: "harnesses" | "chat" | "gateway";
  store: AppStore;
  settings: Settings;
  gateway: GatewayState | undefined;
  onChange: (patch: Partial<Settings>) => void;
};

function list(value: string): string[] {
  return value
    .split(",")
    .map((entry) => entry.trim())
    .filter(Boolean);
}

function gatewayStatus(gateway: GatewayState | undefined): string {
  if (!gateway || gateway.state === "unset") return "Not connected";
  if (gateway.state === "checking") return "Checking…";
  if (gateway.state === "ready") return `Connected through ${gateway.place}`;
  return `Failed: ${gateway.error}`;
}

export function HarnessesSection({ part, store, settings, gateway, onChange }: Props) {
  const [key, setKey] = useState("");
  if (part === "harnesses") {
    const choices = harnessChoices(settings).map((choice) => ({ value: choice.preset, label: choice.label }));
    return (
      <>
        <SettingsCard title="Default harness" hint="The agent new chats start with.">
          <SelectRow
            label="Harness"
            value={settings.default_harness}
            options={choices}
            onChange={(default_harness) => onChange({ default_harness: default_harness as AgentPreset })}
          />
        </SettingsCard>
        <SettingsCard title="Harness commands" hint="The program the runtime runs for each agent. Leave empty for the default.">
          {NATIVE_HARNESSES.map((preset) => (
            <TextRow
              key={preset}
              label={harnessLabel(settings, preset)}
              value={settings.harness_commands[preset] ?? ""}
              placeholder="Default command"
              onChange={(command) =>
                onChange({
                  harness_commands: { ...settings.harness_commands, [preset]: command.trim() === "" ? undefined : command },
                })
              }
            />
          ))}
        </SettingsCard>
        <SettingsCard title="Harness models" hint="Model ids to offer for each agent, separated by commas.">
          {NATIVE_HARNESSES.map((preset) => (
            <TextRow
              key={preset}
              label={harnessLabel(settings, preset)}
              value={(settings.harness_models?.[preset] ?? []).join(", ")}
              placeholder="Runtime default"
              onChange={(models) =>
                onChange({ harness_models: { ...settings.harness_models, [preset]: list(models) } })
              }
            />
          ))}
        </SettingsCard>
      </>
    );
  }

  if (part === "chat") {
    const favorites = settings.model_preferences?.favorites ?? {};
    return (
      <>
        <SettingsCard title="Agents" hint="These tools apply to agents started after the change.">
          <ToggleRow
            label="Code tools for agents"
            hint="Agents can ask editor language servers for diagnostics, definitions, references and renames."
            checked={settings.code_tools === "on"}
            onChange={(on) => onChange({ code_tools: on ? "on" : "off" })}
          />
          <ToggleRow
            label="Extension tools for agents"
            hint="Agents can use tools installed by editor extensions."
            checked={settings.extension_tools === "on"}
            onChange={(on) => onChange({ extension_tools: on ? "on" : "off" })}
          />
        </SettingsCard>
        <SettingsCard title="Composer" hint="How much room the chat composer takes.">
          <SelectRow
            label="Composer height"
            value={settings.composer_height ?? "normal"}
            options={COMPOSER_HEIGHTS}
            onChange={(composer_height) => onChange({ composer_height: composer_height as Settings["composer_height"] })}
          />
        </SettingsCard>
        <SettingsCard title="Chat defaults" hint="The model each chat agent starts with. Leave empty for the runtime default.">
          {chatHarnesses(settings).map((preset) => (
            <TextRow
              key={preset}
              label={harnessLabel(settings, preset)}
              value={settings.chat_defaults?.[preset]?.model ?? ""}
              placeholder="Default model"
              onChange={(model) =>
                onChange({
                  chat_defaults: {
                    ...settings.chat_defaults,
                    [preset]: { ...settings.chat_defaults?.[preset], model: model.trim() === "" ? null : model },
                  },
                })
              }
            />
          ))}
        </SettingsCard>
        <SettingsCard title="Favorite models" hint="Model ids pinned in the picker, separated by commas.">
          {NATIVE_HARNESSES.map((preset) => (
            <TextRow
              key={preset}
              label={harnessLabel(settings, preset)}
              value={(favorites[preset] ?? []).join(", ")}
              placeholder="None"
              onChange={(models) =>
                onChange({
                  model_preferences: {
                    ...settings.model_preferences,
                    favorites: { ...favorites, [preset]: list(models) },
                  },
                })
              }
            />
          ))}
        </SettingsCard>
        <SettingsCard title="Default models" hint="The model a new chat starts with for each agent.">
          {NATIVE_HARNESSES.map((preset) => (
            <TextRow
              key={preset}
              label={harnessLabel(settings, preset)}
              value={settings.model_preferences?.defaults?.[preset] ?? ""}
              placeholder="Runtime default"
              onChange={(model) =>
                onChange({
                  model_preferences: {
                    ...settings.model_preferences,
                    defaults: {
                      ...settings.model_preferences?.defaults,
                      [preset]: model.trim() === "" ? undefined : (model as ModelId),
                    },
                  },
                })
              }
            />
          ))}
        </SettingsCard>
      </>
    );
  }

  const current = gatewayOf(settings);
  const url = current.url ?? "";
  const windows = current.context_windows ?? {};
  const models = gateway?.state === "ready" ? gateway.models : [];

  function saveKey(): void {
    if (url.trim() === "") return;
    sendCommand(store, LOCAL, saveSettingsCommand(settings));
    sendCommand(store, LOCAL, gatewayCheckCommand(url, key === "" ? null : key));
    setKey("");
  }

  return (
    <>
      <SettingsCard title="Connection" hint="A Gateway runs its own tools, such as CLIProxyAPI, and exposes model ids to Krad.">
        <SettingsRow label="Status">
          <strong className={`settings-gateway${gateway?.state === "failed" ? " failed" : ""}`}>{gatewayStatus(gateway)}</strong>
        </SettingsRow>
        <TextRow
          label="Address"
          value={url}
          placeholder="https://gateway.example"
          onChange={(address) => onChange({ gateway: { ...current, url: address.trim() === "" ? null : address } })}
        />
        <TextRow
          label="Key"
          hint="An API key the gateway accepts. It is stored by the runtime, not in this form."
          type="password"
          value={key}
          placeholder="Gateway API key"
          onChange={setKey}
        />
        <SettingsRow label="Actions">
          <div className="settings-actions">
            <button className="button primary" type="button" disabled={url.trim() === ""} onClick={saveKey}>
              Save key
            </button>
            <button
              className="button"
              type="button"
              disabled={url.trim() === ""}
              onClick={() => sendCommand(store, LOCAL, gatewayCheckCommand(url, null))}
            >
              Check again
            </button>
            <button
              className="button"
              type="button"
              disabled={url.trim() === ""}
              onClick={() => sendCommand(store, LOCAL, gatewayForgetKeyCommand(url))}
            >
              Forget key
            </button>
          </div>
        </SettingsRow>
        {models.length > 0 ? (
          <SettingsRow label="Models" hint="Models the gateway reports.">
            <span className="settings-note">{models.map((model) => model.offer.name).join(", ")}</span>
          </SettingsRow>
        ) : null}
      </SettingsCard>
      <SettingsCard title="Context windows" hint="Token context reported for each model id on this gateway.">
        {Object.entries(windows).map(([model, context]) => (
          <NumberRow
            key={model}
            label={model}
            value={context}
            min={1}
            onChange={(next) => {
              const windows = { ...current.context_windows };
              if (next !== undefined && next > 0) windows[model as ModelId] = next;
              else delete windows[model as ModelId];
              onChange({ gateway: { ...current, context_windows: windows } });
            }}
          />
        ))}
        {Object.keys(windows).length === 0 ? (
          <p className="settings-note">Connect the gateway to learn its models.</p>
        ) : null}
      </SettingsCard>
    </>
  );
}
