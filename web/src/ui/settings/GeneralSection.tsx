import type { AttentionRules } from "../../protocol/AttentionRules";
import type { KindRule } from "../../protocol/KindRule";
import type { Settings } from "../../protocol/Settings";
import type { ToastPlacement } from "../../protocol/ToastPlacement";
import {
  attentionOf,
  betaOf,
  planUsageOf,
  spendingOf,
  toastsOf,
  worktreesOf,
} from "../../state/settings";
import { NumberRow, Segmented, SelectRow, SettingsCard, SettingsRow, TextRow, ToggleRow } from "./SettingsControls";
import { Select } from "../primitives/Select";

type Part = "general" | "notifications" | "spending" | "worktrees" | "beta";

const RULE_KINDS: readonly { key: keyof AttentionRules; label: string }[] = [
  { key: "finished", label: "An agent finishes" },
  { key: "asks", label: "An agent asks a question" },
  { key: "permissions", label: "An agent needs permission" },
  { key: "errors", label: "Something fails" },
];

const SOUNDS = [
  { value: "silent", label: "Silent" },
  { value: "chime", label: "Chime" },
  { value: "ping", label: "Ping" },
  { value: "pop", label: "Pop" },
  { value: "bell", label: "Bell" },
] as const;

const PLACEMENTS = [
  { value: "default", label: "Default" },
  { value: "top-left", label: "Top left" },
  { value: "top-right", label: "Top right" },
  { value: "bottom-left", label: "Bottom left" },
  { value: "bottom-right", label: "Bottom right" },
] as const;

export function GeneralSection({
  part,
  settings,
  onChange,
}: {
  part: Part;
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
}) {
  const attention = attentionOf(settings);
  const worktrees = worktreesOf(settings);
  const spending = spendingOf(settings);
  const plan = planUsageOf(settings);
  const beta = betaOf(settings);
  const toasts = toastsOf(settings);

  function setRule(key: keyof AttentionRules, rule: Partial<KindRule>): void {
    onChange({
      attention: {
        ...attention,
        rules: { ...attention.rules, [key]: { ...attention.rules[key], ...rule } },
      },
    });
  }

  function placementValue(): string {
    const placement = toasts.placement;
    if (!placement) return "default";
    return `${placement.y < 0.5 ? "top" : "bottom"}-${placement.x < 0.5 ? "left" : "right"}`;
  }

  function setPlacement(value: string): void {
    const placement: ToastPlacement | null =
      value === "default" ? null : { x: value.endsWith("left") ? 0.06 : 0.94, y: value.startsWith("top") ? 0.06 : 0.94 };
    onChange({ toasts: { ...toasts, placement } });
  }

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

  if (part === "notifications") {
    return (
      <>
        <SettingsCard title="Attention" hint="When Krad calls you back.">
          <ToggleRow
            label="System notifications"
            checked={attention.notifications === "on"}
            onChange={(on) =>
              onChange({ attention: { ...attention, notifications: on ? "on" : "off" } })
            }
          />
          <ToggleRow
            label="Answer from notifications"
            checked={attention.actions === "on"}
            onChange={(on) => onChange({ attention: { ...attention, actions: on ? "on" : "off" } })}
          />
          <ToggleRow
            label="App icon badge"
            hint="Counts what waits for you."
            checked={attention.badge === "on"}
            onChange={(on) => onChange({ attention: { ...attention, badge: on ? "on" : "off" } })}
          />
        </SettingsCard>
        <SettingsCard title="Quiet hours">
          <ToggleRow
            label="Quiet hours"
            checked={attention.quiet_hours.switch === "on"}
            onChange={(on) =>
              onChange({
                attention: {
                  ...attention,
                  quiet_hours: { ...attention.quiet_hours, switch: on ? "on" : "off" },
                },
              })
            }
          />
          <TextRow
            label="From"
            value={attention.quiet_hours.start}
            placeholder="22:00"
            onChange={(start) =>
              onChange({ attention: { ...attention, quiet_hours: { ...attention.quiet_hours, start } } })
            }
          />
          <TextRow
            label="Until"
            value={attention.quiet_hours.end}
            placeholder="08:00"
            onChange={(end) =>
              onChange({ attention: { ...attention, quiet_hours: { ...attention.quiet_hours, end } } })
            }
          />
          <SelectRow
            label="Sounds play"
            value={attention.sound_timing}
            options={[
              { value: "background", label: "In the background" },
              { value: "always", label: "Always" },
            ]}
            onChange={(sound_timing) =>
              onChange({ attention: { ...attention, sound_timing: sound_timing as "background" | "always" } })
            }
          />
        </SettingsCard>
        <SettingsCard title="Events" hint="Choose what each event may do.">
          <div className="settings-rules" role="table" aria-label="Attention events">
            <div className="settings-rule settings-rule-head" role="row">
              <span role="columnheader">Event</span>
              <span role="columnheader">Notify</span>
              <span role="columnheader">Sound</span>
              <span role="columnheader">Count it</span>
            </div>
            {RULE_KINDS.map((kind) => {
              const rule = attention.rules[kind.key];
              return (
                <div className="settings-rule" role="row" key={kind.key}>
                  <span role="cell">{kind.label}</span>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={rule.notify === "on"}
                    aria-label={`Notify when ${kind.label.toLowerCase()}`}
                    className={`settings-switch${rule.notify === "on" ? " on" : ""}`}
                    onClick={() => setRule(kind.key, { notify: rule.notify === "on" ? "off" : "on" })}
                  >
                    <span className="settings-switch-knob" />
                  </button>
                  <Select
                    className="settings-input settings-select settings-rule-sound"
                    aria-label={`Sound when ${kind.label.toLowerCase()}`}
                    value={rule.sound}
                    onChange={(event) => setRule(kind.key, { sound: event.target.value as KindRule["sound"] })}
                  >
                    {SOUNDS.map((sound) => (
                      <option key={sound.value} value={sound.value}>
                        {sound.label}
                      </option>
                    ))}
                  </Select>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={rule.badge === "on"}
                    aria-label={`Count when ${kind.label.toLowerCase()}`}
                    className={`settings-switch${rule.badge === "on" ? " on" : ""}`}
                    onClick={() => setRule(kind.key, { badge: rule.badge === "on" ? "off" : "on" })}
                  >
                    <span className="settings-switch-knob" />
                  </button>
                </div>
              );
            })}
          </div>
        </SettingsCard>
        <SettingsCard title="Toasts" hint="How long a toast stays and where it appears.">
          <SelectRow
            label="Duration"
            value={toasts.lifetime}
            options={[
              { value: "short", label: "Short" },
              { value: "normal", label: "Normal" },
              { value: "long", label: "Long" },
              { value: "until_closed", label: "Until closed" },
            ]}
            onChange={(lifetime) => onChange({ toasts: { ...toasts, lifetime: lifetime as typeof toasts.lifetime } })}
          />
          <SelectRow label="Position" value={placementValue()} options={PLACEMENTS} onChange={setPlacement} />
        </SettingsCard>
      </>
    );
  }

  if (part === "spending") {
    return (
      <>
        <SettingsCard title="Spending" hint="Budgets apply to each group.">
          <NumberRow
            label="Budget per group"
            hint="In dollars. Leave empty for no budget."
            value={spending.group_budget ?? undefined}
            min={0}
            onChange={(group_budget) => onChange({ spending: { ...spending, group_budget: group_budget ?? null } })}
          />
          <NumberRow
            label="Warn at"
            hint="Percent of the budget."
            value={spending.warn_at}
            min={0}
            max={100}
            onChange={(warn_at) => onChange({ spending: { ...spending, warn_at: warn_at ?? 80 } })}
          />
        </SettingsCard>
        <SettingsCard title="Plan usage">
          <SelectRow
            label="Usage bar"
            value={plan.indicator}
            options={[
              { value: "Shown", label: "Shown" },
              { value: "Hidden", label: "Hidden" },
            ]}
            onChange={(indicator) => onChange({ plan_usage: { ...plan, indicator: indicator as typeof plan.indicator } })}
          />
          <NumberRow
            label="Warn at"
            hint="Percent of the plan window."
            value={plan.warn_at}
            min={0}
            max={100}
            onChange={(warn_at) => onChange({ plan_usage: { ...plan, warn_at: warn_at ?? 80 } })}
          />
          <SelectRow
            label="Resume after the limit"
            value={plan.auto_resume}
            options={[
              { value: "Off", label: "Off" },
              { value: "On", label: "On" },
            ]}
            onChange={(auto_resume) => onChange({ plan_usage: { ...plan, auto_resume: auto_resume as typeof plan.auto_resume } })}
          />
        </SettingsCard>
      </>
    );
  }

  if (part === "worktrees") {
    const custom = typeof worktrees.folder === "object" ? worktrees.folder.custom : undefined;
    return (
      <>
        <SettingsCard title="Worktrees">
          <SelectRow
            label="Remove worktrees"
            value={worktrees.cleanup}
            options={[
              { value: "keep", label: "Keep them" },
              { value: "remove_when_merged", label: "Remove when merged" },
            ]}
            onChange={(cleanup) => onChange({ worktrees: { ...worktrees, cleanup: cleanup as typeof worktrees.cleanup } })}
          />
          <SelectRow
            label="Confirm removal"
            value={worktrees.confirm_removal}
            options={[
              { value: "when_changed", label: "When they changed" },
              { value: "never", label: "Never" },
            ]}
            onChange={(confirm_removal) =>
              onChange({ worktrees: { ...worktrees, confirm_removal: confirm_removal as typeof worktrees.confirm_removal } })
            }
          />
          <SelectRow
            label="Worktree folder"
            value={custom !== undefined ? "custom" : "beside_repository"}
            options={[
              { value: "beside_repository", label: "Beside the repository" },
              { value: "custom", label: "A custom folder" },
            ]}
            onChange={(folder) =>
              onChange({
                worktrees: {
                  ...worktrees,
                  folder: folder === "custom" ? { custom: custom ?? "" } : "beside_repository",
                },
              })
            }
          />
          {custom !== undefined ? (
            <TextRow
              label="Custom folder"
              value={custom}
              placeholder="/Users/you/worktrees"
              onChange={(value) => onChange({ worktrees: { ...worktrees, folder: { custom: value } } })}
            />
          ) : null}
          <TextRow
            label="Branch prefix"
            value={worktrees.branch_prefix ?? ""}
            placeholder="krad/"
            onChange={(branch_prefix) => onChange({ worktrees: { ...worktrees, branch_prefix } })}
          />
          <SelectRow
            label="Base branch"
            value={worktrees.base}
            options={[
              { value: "current_head", label: "The current HEAD" },
              { value: "default_branch", label: "The default branch" },
            ]}
            onChange={(base) => onChange({ worktrees: { ...worktrees, base: base as typeof worktrees.base } })}
          />
          <SelectRow
            label="Fetch first"
            value={worktrees.fetch}
            options={[
              { value: "off", label: "No" },
              { value: "fetch_first", label: "Yes" },
            ]}
            onChange={(fetch) => onChange({ worktrees: { ...worktrees, fetch: fetch as typeof worktrees.fetch } })}
          />
          <SelectRow
            label="Copy env files"
            value={worktrees.env_files}
            options={[
              { value: "skip", label: "Skip" },
              { value: "copy", label: "Copy" },
            ]}
            onChange={(env_files) => onChange({ worktrees: { ...worktrees, env_files: env_files as typeof worktrees.env_files } })}
          />
        </SettingsCard>
        <SettingsCard title="Archive">
          <SelectRow
            label="Keep archived"
            hint="How long Archive keeps closed sessions and chats."
            value={settings.archive_retention ?? "always"}
            options={[
              { value: "always", label: "Always" },
              { value: "seven_days", label: "Seven days" },
              { value: "thirty_days", label: "Thirty days" },
              { value: "ninety_days", label: "Ninety days" },
              { value: "not_at_all", label: "Do not keep them" },
            ]}
            onChange={(value) => onChange({ archive_retention: value as Settings["archive_retention"] })}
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
