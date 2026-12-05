import { describe, expect, it } from "vitest";
import type { Settings } from "../../protocol/Settings";
import {
  codeHostCancelCommand,
  codeHostCheckCommand,
  codeHostSignInCommand,
  codeHostSignOutCommand,
  gatewayCheckCommand,
  gatewayForgetKeyCommand,
  removeWebhookCommand,
  saveAcpSettingsCommand,
  saveGatewaySettingsCommand,
  saveMcpSettingsCommand,
  saveSkillSettingsCommand,
  saveWebhookCommand,
  saveWebhookSettingsCommand,
  setSidebarDensityCommand,
  settingsPatchCommand,
  testWebhookCommand,
  useWebhooksCommand,
} from "./settings";

const settings = (sidebar: Settings["sidebar"]): Settings => ({ sidebar }) as Settings;
const base = (extra: Partial<Settings> = {}): Settings => ({ appearance: "System", ...extra }) as Settings;

describe("settings commands", () => {
  it("switches the sidebar density and keeps the rest of the layout", () => {
    const command = setSidebarDensityCommand(
      settings({ density: "normal", hidden: ["agent_counts"], hidden_views: ["Review"] }),
      "compact",
    );
    expect(command).toEqual({
      area: "settings",
      verb: "save",
      settings: {
        sidebar: { density: "compact", hidden: ["agent_counts"], hidden_views: ["Review"] },
      },
    });
  });

  it("adds a layout when the runtime has no sidebar settings yet", () => {
    expect(setSidebarDensityCommand(settings(undefined), "compact")).toMatchObject({
      settings: { sidebar: { density: "compact" } },
    });
  });

  it("patches settings without mutating the saved copy", () => {
    const saved = base({ copy_mode: "Shortcut" });
    const command = settingsPatchCommand(saved, { copy_mode: "Both" });
    expect(saved.copy_mode).toBe("Shortcut");
    expect(command).toMatchObject({ area: "settings", verb: "save", settings: { copy_mode: "Both" } });
    expect(command.settings).not.toBe(saved);
  });

  it("saves integration settings through the settings area", () => {
    const saved = base();
    expect(saveMcpSettingsCommand(saved, { servers: [] })).toMatchObject({
      area: "settings",
      verb: "save",
      settings: { mcp: { servers: [] } },
    });
    expect(saveAcpSettingsCommand(saved, { agents: [] }).settings.acp).toEqual({ agents: [] });
    expect(saveSkillSettingsCommand(saved, { disabled: [] }).settings.skills).toEqual({ disabled: [] });
    expect(saveWebhookSettingsCommand(saved, { hooks: [], last_id: null }).settings.webhooks).toEqual({
      hooks: [],
      last_id: null,
    });
    expect(saveGatewaySettingsCommand(saved, { url: null, models: [], context_windows: {} }).settings.gateway).toEqual({
      url: null,
      models: [],
      context_windows: {},
    });
  });

  it("saves, removes, tests, and applies webhooks through the events area", () => {
    const hook = { id: 4, name: "Builds", url: "https://hooks.example", kinds: ["ci_failed"], signing: "signed" } as const;
    expect(saveWebhookCommand({ ...hook, kinds: [...hook.kinds] })).toEqual({
      area: "events",
      verb: "save_webhook",
      hook: { ...hook, kinds: [...hook.kinds] },
    });
    expect(removeWebhookCommand(4)).toEqual({ area: "events", verb: "remove_webhook", hook: 4 });
    expect(testWebhookCommand(4, "main")).toEqual({
      area: "events",
      verb: "test_webhook",
      hook: 4,
      environment: "main",
    });
    expect(useWebhooksCommand({ hooks: [], last_id: null })).toEqual({
      area: "events",
      verb: "use_webhooks",
      webhooks: { hooks: [], last_id: null },
    });
  });

  it("checks and forgets gateway keys", () => {
    expect(gatewayCheckCommand("http://localhost:4000", "secret")).toEqual({
      area: "gateway",
      verb: "check",
      url: "http://localhost:4000",
      key: "secret",
    });
    expect(gatewayCheckCommand(null, null)).toMatchObject({ verb: "check", url: null, key: null });
    expect(gatewayForgetKeyCommand("http://localhost:4000")).toEqual({
      area: "gateway",
      verb: "forget_key",
      url: "http://localhost:4000",
    });
  });

  it("checks code hosts and drives their sign-in", () => {
    expect(codeHostCheckCommand("Github")).toEqual({ area: "code_host", verb: "check", host: "Github" });
    expect(codeHostSignInCommand({ with: "github_device" })).toEqual({
      area: "code_host",
      verb: "sign_in",
      with: { with: "github_device" },
    });
    expect(codeHostSignInCommand({ with: "gitlab", method: "device_code" })).toMatchObject({
      with: { with: "gitlab", method: "device_code" },
    });
    expect(codeHostCancelCommand("Gitlab")).toEqual({ area: "code_host", verb: "cancel", host: "Gitlab" });
    expect(codeHostSignOutCommand("Github")).toEqual({ area: "code_host", verb: "sign_out", host: "Github" });
  });
});
