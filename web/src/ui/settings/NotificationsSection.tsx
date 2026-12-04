import type { AttentionRules } from "../../protocol/AttentionRules";
import type { KindRule } from "../../protocol/KindRule";
import type { Settings } from "../../protocol/Settings";
import type { ToastPlacement } from "../../protocol/ToastPlacement";
import { attentionOf, toastsOf } from "../../state/settings";
import { Select } from "../primitives/Select";
import { SelectRow, SettingsCard, TextRow, ToggleRow } from "./SettingsControls";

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

export function NotificationsSection({
  settings,
  onChange,
}: {
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
}) {
  const attention = attentionOf(settings);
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

  return (
    <>
      <SettingsCard title="Attention" hint="When Krad calls you back.">
        <ToggleRow
          label="System notifications"
          checked={attention.notifications === "on"}
          onChange={(on) => onChange({ attention: { ...attention, notifications: on ? "on" : "off" } })}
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
          onChange={(start) => onChange({ attention: { ...attention, quiet_hours: { ...attention.quiet_hours, start } } })}
        />
        <TextRow
          label="Until"
          value={attention.quiet_hours.end}
          placeholder="08:00"
          onChange={(end) => onChange({ attention: { ...attention, quiet_hours: { ...attention.quiet_hours, end } } })}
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
