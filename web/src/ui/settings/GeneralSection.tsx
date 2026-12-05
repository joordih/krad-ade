import type { Settings } from "../../protocol/Settings";
import { betaOf } from "../../state/settings";
import { SelectRow, SettingsCard, SettingsRow, Segmented, ToggleRow } from "./SettingsControls";

type Part = "general" | "beta";

export function GeneralSection({
  part,
  settings,
  onChange,
}: {
  part: Part;
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
}) {
  const beta = betaOf(settings);

  if (part === "general") {
    return (
      <>
        <SettingsCard title="Copy" hint="How text leaves a terminal.">
          <Segmented
            label="Copy mode"
            value={settings.copy_mode}
            options={[
              { value: "Shortcut", label: "Shortcut" },
              { value: "OnSelect", label: "On select" },
              { value: "Both", label: "Both" },
            ]}
            onChange={(copy_mode) => onChange({ copy_mode })}
          />
        </SettingsCard>
        <SettingsCard title="Updates & performance">
          <SelectRow
            label="Check for updates"
            hint="Automatic downloads new releases in the background and asks before restarting. Manual only checks from the command palette."
            value={settings.app_updates}
            options={[
              { value: "Automatic", label: "Automatic" },
              { value: "Manual", label: "Manual" },
            ]}
            onChange={(value) => onChange({ app_updates: value as Settings["app_updates"] })}
          />
          <ToggleRow
            label="Performance mode"
            hint="Skips animations and other decorative motion."
            checked={settings.performance_mode === "on"}
            onChange={(on) => onChange({ performance_mode: on ? "on" : "off" })}
          />
        </SettingsCard>
        <SettingsCard title="Integrations">
          <SelectRow
            label="API discovery file"
            hint="Lets local tools find the runtime automatically."
            value={settings.api_discovery_file ?? "off"}
            options={[
              { value: "on", label: "Written" },
              { value: "off", label: "Not written" },
            ]}
            onChange={(value) => onChange({ api_discovery_file: value as Settings["api_discovery_file"] })}
          />
        </SettingsCard>
      </>
    );
  }

  return (
    <SettingsCard title="Composer (beta)" hint="Try the redesigned composer and model picker. Every feature stays, and you can switch back at any time.">
      <SelectRow
        label="Composer"
        value={beta.composer}
        options={[
          { value: "classic", label: "Classic" },
          { value: "tray", label: "Tray" },
        ]}
        onChange={(composer) => onChange({ beta: { ...beta, composer: composer as typeof beta.composer } })}
      />
      <SelectRow
        label="Model picker"
        value={beta.model_picker}
        options={[
          { value: "side", label: "Side by side" },
          { value: "stacked", label: "Stacked" },
        ]}
        onChange={(model_picker) => onChange({ beta: { ...beta, model_picker: model_picker as typeof beta.model_picker } })}
      />
      <SettingsRow label="Every other feature" hint="The beta changes only the look of the composer.">
        <span className="settings-note">Stays the same</span>
      </SettingsRow>
    </SettingsCard>
  );
}
