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

export type SettingsSectionId =
  | "general"
  | "appearance"
  | "chat"
  | "terminal"
  | "harnesses"
  | "gateway"
  | "mcp"
  | "acp"
  | "skills"
  | "webhooks"
  | "code-hosts"
  | "cloud-runners"
  | "extensions"
  | "notifications"
  | "spending"
  | "worktrees"
  | "beta";

export type SettingsGroupId = "app" | "agents" | "workspace";

export type SettingsSection = {
  id: SettingsSectionId;
  group: SettingsGroupId;
  title: string;
  description: string;
  icon: string;
  settings: readonly string[];
};

export const SETTINGS_GROUPS: readonly { id: SettingsGroupId; label: string }[] = [
  { id: "app", label: "App" },
  { id: "agents", label: "Agents" },
  { id: "workspace", label: "Workspace" },
];

export const SETTINGS_SECTIONS: readonly SettingsSection[] = [
  {
    id: "general",
    group: "app",
    title: "General",
    description: "Copying, updates, performance, and the features you try first.",
    icon: "settings-02",
    settings: ["Copy mode", "App updates", "Check for updates", "Automatic", "Manual", "Performance mode", "API discovery file"],
  },
  {
    id: "appearance",
    group: "app",
    title: "Appearance & Theme Tuning",
    description: "Light and dark themes, tuning, fonts, and window material.",
    icon: "sun-03",
    settings: [
      "Appearance",
      "Light",
      "Dark",
      "System",
      "Light theme",
      "Dark theme",
      "Theme tuning",
      "Accent",
      "Surfaces",
      "Diff colors",
      "Interface scale",
      "Interface font",
      "Sidebar density",
      "File icon colors",
      "Window material",
      "Window tint",
    ],
  },
  {
    id: "chat",
    group: "app",
    title: "Chat & Composer",
    description: "Chat defaults, model preferences, favorites, and the composer.",
    icon: "bubble-chat",
    settings: [
      "Chat defaults",
      "Default model",
      "Model preferences",
      "Favorites",
      "Code tools for agents",
      "Extension tools for agents",
      "Composer height",
      "Chat composer",
    ],
  },
  {
    id: "terminal",
    group: "app",
    title: "Terminal",
    description: "Terminal and editor fonts, size, and ligatures.",
    icon: "computer-terminal-01",
    settings: ["Terminal font", "Editor font", "Font family", "Font size", "Ligatures", "Copy mode"],
  },
  {
    id: "harnesses",
    group: "agents",
    title: "Harnesses & Models",
    description: "Default harness, harness commands, and per-harness models.",
    icon: "layers-01",
    settings: ["Default harness", "Harness commands", "Harness models", "Agent CLIs", "Claude Code", "Codex", "opencode", "Antigravity"],
  },
  {
    id: "gateway",
    group: "agents",
    title: "Gateway",
    description: "The gateway address, key, models, and connection.",
    icon: "flow-connection",
    settings: ["Gateway", "Connection", "Address", "Key", "Save key", "Check again", "Forget key", "Models", "Context window"],
  },
  {
    id: "mcp",
    group: "agents",
    title: "MCP",
    description: "Servers started with every Gateway chat.",
    icon: "plug-socket",
    settings: ["MCP", "Servers", "Command", "Arguments", "Environment", "Address", "Headers", "Projects", "Trusted", "Ignored"],
  },
  {
    id: "acp",
    group: "agents",
    title: "ACP",
    description: "Agents that speak the Agent Client Protocol.",
    icon: "user-group",
    settings: ["ACP", "Known agents", "Your agents", "Program", "Arguments", "Terminal command", "Environment variables"],
  },
  {
    id: "skills",
    group: "agents",
    title: "Skills",
    description: "The skill library and the skills agents may call.",
    icon: "ai-magic",
    settings: ["Skills", "Skill library", "Enabled", "Disabled", "Claude skills"],
  },
  {
    id: "webhooks",
    group: "workspace",
    title: "Webhooks",
    description: "Send app events to a webhook address.",
    icon: "sent",
    settings: ["Webhooks", "Add webhook", "Name", "Address", "Secret", "Events", "Send test", "Remove"],
  },
  {
    id: "code-hosts",
    group: "workspace",
    title: "Code Hosts",
    description: "GitHub and GitLab sign-in and review access.",
    icon: "git-branch",
    settings: ["Code hosts", "GitHub", "GitLab", "Sign in", "Sign out", "Host", "Application ID", "Device code"],
  },
  {
    id: "cloud-runners",
    group: "workspace",
    title: "Cloud Runners",
    description: "Machines that run cloud sessions over SSH.",
    icon: "cloud",
    settings: ["Cloud runners", "Add runner", "SSH destination", "Reconnect", "Remove", "Offline webhooks", "Runners"],
  },
  {
    id: "extensions",
    group: "workspace",
    title: "Extensions & Toolchains",
    description: "Extensions, language servers, toolchains, Java, and voice.",
    icon: "layout-bottom",
    settings: [
      "Extensions",
      "Installed extensions",
      "Add extension",
      "Server runtimes",
      "Toolchain activation",
      "Java engine",
      "Microphone",
      "Dictation model",
      "App updates",
    ],
  },
  {
    id: "notifications",
    group: "workspace",
    title: "Notifications & Toasts",
    description: "When Krad gets your attention and how toasts behave.",
    icon: "notification-01",
    settings: [
      "Notifications",
      "System notifications",
      "Answer from notifications",
      "Sounds",
      "Quiet hours",
      "App icon badge",
      "Events",
      "Toasts",
      "Toast duration",
      "Toast position",
    ],
  },
  {
    id: "spending",
    group: "workspace",
    title: "Spending & Plan Usage",
    description: "Budgets, warnings, and the plan usage indicator.",
    icon: "target-02",
    settings: ["Spending", "Budget per group", "Warn at", "Plan usage", "Usage bar", "Resume after the limit"],
  },
  {
    id: "worktrees",
    group: "workspace",
    title: "Worktrees & Archive",
    description: "How worktrees are created and removed, and how long the archive keeps chats.",
    icon: "git-merge",
    settings: [
      "Worktrees",
      "Remove merged worktrees",
      "Confirm removal",
      "Worktree folder",
      "Branch prefix",
      "Base branch",
      "Fetch first",
      "Copy env files",
      "Archive retention",
    ],
  },
  {
    id: "beta",
    group: "workspace",
    title: "Beta",
    description: "Try the redesigned composer and model picker.",
    icon: "flash",
    settings: ["Beta", "Composer", "Composer (beta)", "Model picker"],
  },
];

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

export const DEFAULT_BETA: BetaSettings = { composer: "classic", model_picker: "side" };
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

export function sectionOf(id: SettingsSectionId): SettingsSection {
  return SETTINGS_SECTIONS.find((section) => section.id === id) ?? SETTINGS_SECTIONS[0]!;
}

export function searchSettings(query: string): SettingsSection[] {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return [...SETTINGS_SECTIONS];
  return SETTINGS_SECTIONS.filter((section) => {
    const haystack = [section.title, section.description, ...section.settings].join(" ").toLowerCase();
    return words.every((word) => haystack.includes(word));
  });
}

export function nextSection(current: SettingsSectionId, step: number): SettingsSectionId {
  const index = SETTINGS_SECTIONS.findIndex((section) => section.id === current);
  if (index < 0) return SETTINGS_SECTIONS[0]!.id;
  const next = Math.min(Math.max(index + step, 0), SETTINGS_SECTIONS.length - 1);
  return SETTINGS_SECTIONS[next]!.id;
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
