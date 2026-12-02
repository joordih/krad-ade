import type { Command } from "../../protocol/Command";
import type { Settings } from "../../protocol/Settings";
import type { SettingsCommand } from "../../protocol/SettingsCommand";
import type { SidebarDensity } from "../../protocol/SidebarDensity";

export type SettingsEditCommand = { area: "settings" } & SettingsCommand;

export function saveSettingsCommand(settings: Settings): SettingsEditCommand {
  return { area: "settings", verb: "save", settings };
}

export function setSidebarDensityCommand(settings: Settings, density: SidebarDensity): Command {
  return saveSettingsCommand({
    ...settings,
    sidebar: { ...settings.sidebar, density },
  });
}
