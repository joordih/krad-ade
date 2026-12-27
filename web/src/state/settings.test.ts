import { describe, expect, it } from "vitest";
import type { Settings } from "../protocol/Settings";
import {
  DEFAULT_ATTENTION,
  DEFAULT_BETA,
  DEFAULT_TOASTS,
  DEFAULT_WEBHOOKS,
  confirmLeaveSettings,
  nextSection,
  nextWebhookId,
  patchSettings,
  resetSettings,
  searchSettings,
  sectionOf,
  SETTINGS_SECTIONS,
  settingsDirty,
  settingsReloadNeeded,
  themesOf,
  webhooksOf,
  webhooksChanged,
  withSetting,
  worktreesOf,
} from "./settings";

function settings(extra: Partial<Settings> = {}): Settings {
  return {
    appearance: "System",
    code_tools: "off",
    extension_tools: "off",
    default_harness: "ClaudeCode",
    harness_commands: {},
    copy_mode: "Shortcut",
    terminal_font: { family: null, size: null, ligatures: "Off" },
    editor_font: { family: null, size: null, ligatures: "Off" },
    interface_font: { family: null, size: null, ligatures: "Off" },
    window_material: "Opaque",
    app_updates: "Automatic",
    ...extra,
  };
}

describe("settings sections", () => {
  it("lists every section once in navigation order", () => {
    expect(SETTINGS_SECTIONS).toHaveLength(17);
    expect(new Set(SETTINGS_SECTIONS.map((section) => section.id)).size).toBe(17);
    expect(SETTINGS_SECTIONS.map((section) => section.title)).toEqual([
      "General",
      "Appearance & Theme Tuning",
      "Chat & Composer",
      "Terminal",
      "Harnesses & Models",
      "Gateway",
      "MCP",
      "ACP",
      "Skills",
      "Webhooks",
      "Code Hosts",
      "Cloud Runners",
      "Extensions & Toolchains",
      "Notifications & Toasts",
      "Spending & Plan Usage",
      "Worktrees & Archive",
      "Beta",
    ]);
  });

  it("finds a section by id and clamps navigation at the ends", () => {
    expect(sectionOf("mcp").title).toBe("MCP");
    expect(nextSection("general", 1)).toBe("appearance");
    expect(nextSection("general", -1)).toBe("general");
    expect(nextSection("beta", 4)).toBe("beta");
  });
});

describe("settings search", () => {
  it("returns every section for an empty query", () => {
    expect(searchSettings("")).toEqual([...SETTINGS_SECTIONS]);
    expect(searchSettings("   ")).toHaveLength(17);
  });

  it("matches titles, descriptions, and setting names", () => {
    expect(searchSettings("theme").map((section) => section.id)).toEqual(["appearance"]);
    expect(searchSettings("webhook address").map((section) => section.id)).toEqual(["webhooks"]);
    expect(searchSettings("quiet hours").map((section) => section.id)).toEqual(["notifications"]);
    expect(searchSettings("java").map((section) => section.id)).toEqual(["extensions"]);
    expect(searchSettings("worktree").map((section) => section.id)).toEqual(["worktrees"]);
  });

  it("requires every word and drops sections that match nothing", () => {
    expect(searchSettings("gateway key").map((section) => section.id)).toEqual(["gateway"]);
    expect(searchSettings("gateway toast")).toEqual([]);
    expect(searchSettings("zzz")).toEqual([]);
  });
});

describe("settings drafts", () => {
  it("patches immutably and reports dirtiness", () => {
    const saved = settings({ copy_mode: "Shortcut" });
    const draft = patchSettings(saved, { copy_mode: "Both" });
    expect(saved.copy_mode).toBe("Shortcut");
    expect(draft.copy_mode).toBe("Both");
    expect(settingsDirty(saved, draft)).toBe(true);
    expect(settingsDirty(saved, { ...saved })).toBe(false);
    expect(withSetting(saved, "appearance", "Dark").appearance).toBe("Dark");
    expect(saved.appearance).toBe("System");
  });

  it("resets to the saved settings", () => {
    const saved = settings();
    expect(resetSettings(saved)).toBe(saved);
  });

  it("detects nested and key-order insensitive changes", () => {
    const saved = settings({ sidebar: { density: "normal" } });
    expect(settingsDirty(saved, { ...saved, sidebar: { density: "normal" } })).toBe(false);
    expect(settingsDirty(saved, { ...saved, sidebar: { density: "compact" } })).toBe(true);
    expect(settingsDirty(saved, { ...saved, attention: DEFAULT_ATTENTION })).toBe(true);
  });
});

describe("settings defaults", () => {
  it("falls back to desktop defaults for unset sections", () => {
    const empty = settings();
    expect(themesOf(empty)).toEqual({ light: "krad-light", dark: "krad-dark" });
    expect(worktreesOf(empty)).toEqual({
      cleanup: "keep",
      folder: "beside_repository",
      base: "current_head",
      fetch: "off",
      env_files: "skip",
      confirm_removal: "when_changed",
    });
    expect(empty.attention).toBeUndefined();
    expect(DEFAULT_ATTENTION.quiet_hours.start).toBe("22:00");
    expect(DEFAULT_TOASTS.lifetime).toBe("normal");
    expect(DEFAULT_BETA.composer).toBe("classic");
    expect(DEFAULT_BETA.home).toBe("classic");
    expect(webhooksOf(empty)).toEqual(DEFAULT_WEBHOOKS);
  });

  it("issues the next webhook id above the stored hooks and last id", () => {
    expect(nextWebhookId(settings())).toBe(1);
    expect(
      nextWebhookId(
        settings({
          webhooks: { last_id: 7, hooks: [{ id: 3, name: "a", url: "https://a", kinds: ["ping"], signing: "unsigned" }] },
        }),
      ),
    ).toBe(8);
  });
});

describe("theme reload", () => {
  it("asks for a reload when appearance, themes, tuning, or window colors change", () => {
    const saved = settings();
    expect(settingsReloadNeeded(saved, { ...saved, appearance: "Dark" })).toBe(true);
    expect(settingsReloadNeeded(saved, { ...saved, themes: { light: "a", dark: "b" } })).toBe(true);
    expect(settingsReloadNeeded(saved, { ...saved, theme_tuning: { sidebar_opacity: 60 } })).toBe(true);
    expect(settingsReloadNeeded(saved, { ...saved, window_material: "Glass" })).toBe(true);
    expect(settingsReloadNeeded(saved, { ...saved, window_tint: { hue: "blue" } })).toBe(true);
  });

  it("leaves unrelated edits alone", () => {
    const saved = settings();
    expect(settingsReloadNeeded(saved, { ...saved, copy_mode: "Both" })).toBe(false);
    expect(settingsReloadNeeded(saved, { ...saved, app_updates: "Manual" })).toBe(false);
  });
});

describe("settings navigation guard", () => {
  it("asks before leaving only when there are unsaved changes", async () => {
    let asked = 0;
    const ask = async () => {
      asked += 1;
      return false;
    };
    await expect(confirmLeaveSettings(false, ask)).resolves.toBe(true);
    expect(asked).toBe(0);
    await expect(confirmLeaveSettings(true, ask)).resolves.toBe(false);
    expect(asked).toBe(1);
  });
});

describe("webhook delivery", () => {
  it("detects webhook edits without reacting to other settings", () => {
    const saved = settings();
    expect(webhooksChanged(saved, { ...saved, copy_mode: "Both" })).toBe(false);
    expect(webhooksChanged(saved, { ...saved, webhooks: DEFAULT_WEBHOOKS })).toBe(true);
  });
});
