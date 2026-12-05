import type { AcpSettings } from "../../protocol/AcpSettings";
import type { CloudSettings } from "../../protocol/CloudSettings";
import type { CodeHost } from "../../protocol/CodeHost";
import type { CodeHostCommand } from "../../protocol/CodeHostCommand";
import type { Command } from "../../protocol/Command";
import type { EnvironmentName } from "../../protocol/EnvironmentName";
import type { EventsCommand } from "../../protocol/EventsCommand";
import type { GatewayCommand } from "../../protocol/GatewayCommand";
import type { GatewayKey } from "../../protocol/GatewayKey";
import type { GatewaySettings } from "../../protocol/GatewaySettings";
import type { GatewayUrl } from "../../protocol/GatewayUrl";
import type { GitlabSettings } from "../../protocol/GitlabSettings";
import type { McpSettings } from "../../protocol/McpSettings";
import type { Settings } from "../../protocol/Settings";
import type { SettingsCommand } from "../../protocol/SettingsCommand";
import type { SidebarDensity } from "../../protocol/SidebarDensity";
import type { SignInWith } from "../../protocol/SignInWith";
import type { SkillSettings } from "../../protocol/SkillSettings";
import type { Webhook } from "../../protocol/Webhook";
import type { WebhookId } from "../../protocol/WebhookId";
import type { WebhookSettings } from "../../protocol/WebhookSettings";

export type SettingsEditCommand = { area: "settings" } & SettingsCommand;
export type SaveSettingsCommand = Extract<SettingsEditCommand, { verb: "save" }>;
export type EventsEditCommand = { area: "events" } & EventsCommand;
export type GatewayEditCommand = { area: "gateway" } & GatewayCommand;
export type CodeHostEditCommand = { area: "code_host" } & CodeHostCommand;

export function saveSettingsCommand(settings: Settings): SaveSettingsCommand {
  return { area: "settings", verb: "save", settings };
}

export function settingsPatchCommand(settings: Settings, patch: Partial<Settings>): SaveSettingsCommand {
  return saveSettingsCommand({ ...settings, ...patch });
}

export function setSidebarDensityCommand(settings: Settings, density: SidebarDensity): Command {
  return saveSettingsCommand({
    ...settings,
    sidebar: { ...settings.sidebar, density },
  });
}

export function saveMcpSettingsCommand(settings: Settings, mcp: McpSettings): SaveSettingsCommand {
  return settingsPatchCommand(settings, { mcp });
}

export function saveAcpSettingsCommand(settings: Settings, acp: AcpSettings): SaveSettingsCommand {
  return settingsPatchCommand(settings, { acp });
}

export function saveSkillSettingsCommand(settings: Settings, skills: SkillSettings): SaveSettingsCommand {
  return settingsPatchCommand(settings, { skills });
}

export function saveWebhookSettingsCommand(settings: Settings, webhooks: WebhookSettings): SaveSettingsCommand {
  return settingsPatchCommand(settings, { webhooks });
}

export function saveGatewaySettingsCommand(settings: Settings, gateway: GatewaySettings): SaveSettingsCommand {
  return settingsPatchCommand(settings, { gateway });
}

export function saveGitlabSettingsCommand(settings: Settings, gitlab: GitlabSettings): SaveSettingsCommand {
  return settingsPatchCommand(settings, { gitlab });
}

export function saveCloudSettingsCommand(settings: Settings, cloud: CloudSettings): SaveSettingsCommand {
  return settingsPatchCommand(settings, { cloud });
}

export function useWebhooksCommand(webhooks: WebhookSettings): EventsEditCommand {
  return { area: "events", verb: "use_webhooks", webhooks };
}

export function saveWebhookCommand(hook: Webhook): EventsEditCommand {
  return { area: "events", verb: "save_webhook", hook };
}

export function removeWebhookCommand(hook: WebhookId): EventsEditCommand {
  return { area: "events", verb: "remove_webhook", hook };
}

export function testWebhookCommand(hook: WebhookId, environment: EnvironmentName): EventsEditCommand {
  return { area: "events", verb: "test_webhook", hook, environment };
}

export function gatewayCheckCommand(url: GatewayUrl | null, key: GatewayKey | null): GatewayEditCommand {
  return { area: "gateway", verb: "check", url, key };
}

export function gatewayForgetKeyCommand(url: GatewayUrl): GatewayEditCommand {
  return { area: "gateway", verb: "forget_key", url };
}

export function codeHostCheckCommand(host: CodeHost): CodeHostEditCommand {
  return { area: "code_host", verb: "check", host };
}

export function codeHostSignInCommand(withSignIn: SignInWith): CodeHostEditCommand {
  return { area: "code_host", verb: "sign_in", with: withSignIn };
}

export function codeHostCancelCommand(host: CodeHost): CodeHostEditCommand {
  return { area: "code_host", verb: "cancel", host };
}

export function codeHostSignOutCommand(host: CodeHost): CodeHostEditCommand {
  return { area: "code_host", verb: "sign_out", host };
}
