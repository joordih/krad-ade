import { describe, expect, it } from "vitest";
import type { HostsSnapshot } from "../protocol/HostsSnapshot";
import {
  adaptedHarness,
  chatHarness,
  chatHarnesses,
  defaultChatHarness,
  detectedAgents,
  DEFAULT_CHAT_HARNESS,
  harnessChoices,
  harnessIcon,
  harnessLabel,
  harnessTone,
  readsSharedSkills,
  switchableHarnesses,
  type HarnessSource,
} from "./harnesses";

const settings: HarnessSource = {
  default_harness: "Codex",
  acp: { agents: [{ id: "my-agent", name: "My Agent", program: "my-agent" }] },
};

describe("harness choices", () => {
  it("lists the native harnesses and the configured ACP agents", () => {
    const choices = harnessChoices(settings);
    expect(choices.map((choice) => choice.label)).toEqual([
      "Shell",
      "Claude Code",
      "Codex",
      "opencode",
      "Antigravity",
      "Command Code",
      "Gateway",
      "My Agent (ACP)",
    ]);
    expect(choices.at(-1)?.preset).toBe("Acp:my-agent");
    expect(choices.at(-1)?.icon).toBe("plug-socket");
  });

  it("lists the chat harnesses in the desktop's chat order, including built-in ACP agents", () => {
    expect(chatHarnesses(settings)).toEqual([
      "Acp:claude-code-acp",
      "ClaudeCode",
      "Opencode",
      "Codex",
      "Gateway",
      "Acp:codex-acp",
      "Acp:opencode",
      "Acp:gemini-cli",
      "Acp:antigravity",
      "Acp:command-code",
      "Acp:my-agent",
    ]);
  });

  it("reads the agents found on this computer or on the environment's SSH host", () => {
    const hosts = {
      hosts: [{ environment: "remote", agents: ["Codex"] }],
      prompts: [],
      local: [
        { place: { place: "wsl", distro: "Ubuntu" }, agents: ["Opencode"] },
        { place: { place: "native" }, agents: ["ClaudeCode", "Codex"] },
      ],
      adapters: [],
    } as unknown as HostsSnapshot;
    expect(detectedAgents(hosts, "work", { kind: "local" })).toEqual(["ClaudeCode", "Codex"]);
    expect(detectedAgents(hosts, "remote", { kind: "ssh", destination: "box" } as never)).toEqual(["Codex"]);
    expect(detectedAgents(undefined, "work", undefined)).toEqual([]);
  });

  it("offers a fresh chat the other harnesses found here, including Antigravity over ACP and respecting offered_twin", () => {
    const ready = { state: "ready", place: { place: "native" }, models: [] } as never;
    const place = {
      current: "ClaudeCode" as const,
      detected: ["ClaudeCode", "Acp:claude-code-acp", "Codex", "Acp:antigravity", "Acp:my-agent"] as const,
      gateway: ready,
      inCloud: false,
    };
    expect(switchableHarnesses(settings, place)).toEqual(["Codex", "Gateway", "Acp:antigravity", "Acp:my-agent"]);
    expect(switchableHarnesses(settings, { ...place, inCloud: true })).toEqual(["Codex", "Acp:antigravity", "Acp:my-agent"]);
    expect(switchableHarnesses(settings, { ...place, gateway: { state: "checking" } })).toEqual([
      "Codex",
      "Acp:antigravity",
      "Acp:my-agent",
    ]);
    expect(switchableHarnesses({ ...settings, offered_twin: "Acp" }, { ...place, current: "Codex" })).toEqual([
      "Acp:claude-code-acp",
      "Gateway",
      "Acp:antigravity",
      "Acp:my-agent",
    ]);
  });

  it("uses the default harness when it can chat, maps Antigravity to its ACP agent, and falls back otherwise", () => {
    expect(defaultChatHarness(settings)).toBe("Codex");
    expect(defaultChatHarness({ default_harness: "Shell" })).toBe(DEFAULT_CHAT_HARNESS);
    expect(defaultChatHarness({ default_harness: "Antigravity" })).toBe("Acp:antigravity");
    expect(chatHarness("Antigravity")).toBe("Acp:antigravity");
    expect(defaultChatHarness(undefined)).toBe(DEFAULT_CHAT_HARNESS);
    expect(readsSharedSkills("ClaudeCode")).toBe(true);
    expect(readsSharedSkills("Codex")).toBe(false);
    expect(readsSharedSkills("Acp:antigravity")).toBe(false);
    expect(readsSharedSkills(undefined)).toBe(false);
  });

  it("names and draws native, built-in ACP and custom ACP harnesses", () => {
    expect(harnessLabel(settings, "ClaudeCode")).toBe("Claude Code");
    expect(harnessLabel(settings, "Acp:claude-code-acp")).toBe("Claude Code");
    expect(harnessLabel(settings, "Acp:antigravity")).toBe("Antigravity (ACP)");
    expect(harnessLabel(settings, "Acp:my-agent")).toBe("My Agent (ACP)");
    expect(harnessLabel(undefined, "Acp:gone")).toBe("gone");
    expect(harnessIcon("Codex")).toBe("brand-openai");
    expect(harnessIcon("Acp:claude-code-acp")).toBe("brand-claude");
    expect(harnessTone("Acp:claude-code-acp")).toBe("brand");
  });

  it("draws Antigravity with its own mark, keeps Gemini CLI on the Gemini mark, and maps adapters to their native rail harness", () => {
    expect(harnessLabel(undefined, "Antigravity")).toBe("Antigravity");
    expect(harnessIcon("Antigravity")).toBe("brand-antigravity");
    expect(harnessTone("Antigravity")).toBe("antigravity");
    expect(harnessIcon("Acp:antigravity")).toBe("brand-antigravity");
    expect(harnessTone("Acp:antigravity")).toBe("antigravity");
    expect(harnessIcon("Acp:gemini-cli")).toBe("brand-gemini");
    expect(harnessTone("Acp:gemini-cli")).toBe("gemini");
    expect(adaptedHarness("Acp:antigravity")).toBe("Antigravity");
    expect(adaptedHarness("Acp:opencode")).toBe("Opencode");
    expect(adaptedHarness("Acp:gemini-cli")).toBe("Acp:gemini-cli");
  });
});
