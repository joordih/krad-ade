import type { AcpSettings } from "../protocol/AcpSettings";
import type { AttentionSettings } from "../protocol/AttentionSettings";
import type { BetaSettings } from "../protocol/BetaSettings";
import type { CloudSettings } from "../protocol/CloudSettings";
import type { GatewaySettings } from "../protocol/GatewaySettings";
import type { GitlabSettings } from "../protocol/GitlabSettings";
import type { KindRule } from "../protocol/KindRule";
import type { McpSettings } from "../protocol/McpSettings";
import type { PlanUsageSettings } from "../protocol/PlanUsageSettings";
import type { Settings } from "../protocol/Settings";
import type { SidebarLayout } from "../protocol/SidebarLayout";
import type { SkillSettings } from "../protocol/SkillSettings";
import type { SpendSettings } from "../protocol/SpendSettings";
import type { ThemeSelection } from "../protocol/ThemeSelection";
import type { ToastSettings } from "../protocol/ToastSettings";
import type { WebhookSettings } from "../protocol/WebhookSettings";
import type { WindowTint } from "../protocol/WindowTint";
import type { WorktreeSettings } from "../protocol/WorktreeSettings";

export {
  nextSection,
  searchSettings,
  sectionOf,
  SETTINGS_GROUPS,
  SETTINGS_SECTIONS,
} from "./settingsSections";
export type {
  SettingsGroupId,
  SettingsSection,
  SettingsSectionId,
} from "./settingsSections";

export const DEFAULT_THEMES: ThemeSelection = { light: "krad-light", dark: "krad-dark" };

const DEFAULT_KIND_RULE: KindRule = { notify: "on", sound: "silent", badge: "on" };

export const DEFAULT_ATTENTION: AttentionSettings = {
  notifications: "on",
  actions: "on",
  badge: "on",
  sound_timing: "background",
  quiet_hours: { switch: "off", start: "22:00", end: "08:00" },
  rules: {
    finished: DEFAULT_KIND_RULE,
    asks: DEFAULT_KIND_RULE,
    permissions: DEFAULT_KIND_RULE,
    errors: DEFAULT_KIND_RULE,
  },
};

export const DEFAULT_TOASTS: ToastSettings = { lifetime: "normal", placement: null };

export const DEFAULT_WORKTREES: WorktreeSettings = {
  cleanup: "keep",
  folder: "beside_repository",
  base: "current_head",
  fetch: "off",
  env_files: "skip",
  confirm_removal: "when_changed",
};

export const DEFAULT_BETA: BetaSettings = { composer: "classic", model_picker: "side", home: "classic" };
export const DEFAULT_SPENDING: SpendSettings = { group_budget: null, warn_at: 80, prices: [] };
export const DEFAULT_PLAN_USAGE: PlanUsageSettings = { indicator: "Shown", warn_at: 80, auto_resume: "Off" };
export const DEFAULT_WEBHOOKS: WebhookSettings = { hooks: [], last_id: null };
export const DEFAULT_SIDEBAR: SidebarLayout = { density: "normal", hidden: [], hidden_views: [] };
export const DEFAULT_GITLAB: GitlabSettings = { host: "", client_id: "", sign_in: "browser" };

export function themesOf(settings: Settings): ThemeSelection {
  return settings.themes ?? DEFAULT_THEMES;
}

export function attentionOf(settings: Settings): AttentionSettings {
  return settings.attention ?? DEFAULT_ATTENTION;
}

export function toastsOf(settings: Settings): ToastSettings {
  return settings.toasts ?? DEFAULT_TOASTS;
}

export function worktreesOf(settings: Settings): WorktreeSettings {
  return settings.worktrees ?? DEFAULT_WORKTREES;
}

export function betaOf(settings: Settings): BetaSettings {
  return settings.beta ?? DEFAULT_BETA;
}

export function spendingOf(settings: Settings): SpendSettings {
  return settings.spending ?? DEFAULT_SPENDING;
}

export function planUsageOf(settings: Settings): PlanUsageSettings {
  return settings.plan_usage ?? DEFAULT_PLAN_USAGE;
}

export function webhooksOf(settings: Settings): WebhookSettings {
  return settings.webhooks ?? DEFAULT_WEBHOOKS;
}

export function gatewayOf(settings: Settings): GatewaySettings {
  return settings.gateway ?? { url: null, models: [], context_windows: {} };
}

export function mcpOf(settings: Settings): McpSettings {
  return settings.mcp ?? { servers: [], projects: {} };
}

export function acpOf(settings: Settings): AcpSettings {
  return settings.acp ?? { agents: [] };
}

export function skillsOf(settings: Settings): SkillSettings {
  return settings.skills ?? { disabled: [] };
}

export function gitlabOf(settings: Settings): GitlabSettings {
  return settings.gitlab ?? DEFAULT_GITLAB;
}

export function sidebarOf(settings: Settings): SidebarLayout {
  return settings.sidebar ?? DEFAULT_SIDEBAR;
}

export function windowTintOf(settings: Settings): WindowTint {
  return settings.window_tint ?? { hue: null, opacity: null };
}

export function cloudOf(settings: Settings): CloudSettings {
  return settings.cloud ?? { max_sessions: 4, runners: [], last_id: null, stopping: [] };
}

function canonical(value: unknown): string {
  if (value === null || typeof value !== "object") return JSON.stringify(value) ?? "undefined";
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  const record = value as Record<string, unknown>;
  const keys = Object.keys(record).sort();
  return `{${keys.map((key) => `${JSON.stringify(key)}:${canonical(record[key])}`).join(",")}}`;
}

export function settingsDirty(saved: Settings, draft: Settings): boolean {
  return canonical(saved) !== canonical(draft);
}

export async function confirmLeaveSettings(dirty: boolean, ask: () => Promise<boolean>): Promise<boolean> {
  if (!dirty) return true;
  return ask();
}

export function resetSettings(saved: Settings): Settings {
  return saved;
}

export function patchSettings(settings: Settings, patch: Partial<Settings>): Settings {
  return { ...settings, ...patch };
}

export function withSetting<K extends keyof Settings>(settings: Settings, key: K, value: Settings[K]): Settings {
  return { ...settings, [key]: value };
}

const RELOAD_KEYS: readonly (keyof Settings)[] = [
  "appearance",
  "themes",
  "theme_tuning",
  "interface_font",
  "file_icon_colors",
  "window_material",
  "window_tint",
];

export function settingsReloadNeeded(before: Settings, after: Settings): boolean {
  return RELOAD_KEYS.some((key) => canonical(before[key]) !== canonical(after[key]));
}

export function webhooksChanged(before: Settings, after: Settings): boolean {
  return canonical(before.webhooks) !== canonical(after.webhooks);
}

export function nextWebhookId(settings: Settings): number {
  const hooks = webhooksOf(settings);
  const highest = Math.max(0, hooks.last_id ?? 0, ...(hooks.hooks ?? []).map((hook) => hook.id));
  return highest + 1;
}
