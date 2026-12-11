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
    settings: ["Default harness", "Harness commands", "Harness models", "Agent CLIs", "Claude Code", "Codex", "opencode", "Antigravity", "Command Code"],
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
