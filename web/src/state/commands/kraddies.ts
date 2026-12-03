import type { Automation } from "../../protocol/Automation";
import type { AutomationKey } from "../../protocol/AutomationKey";
import type { DigestDraft } from "../../protocol/DigestDraft";
import type { DigestId } from "../../protocol/DigestId";
import type { EnvironmentName } from "../../protocol/EnvironmentName";
import type { Kraddie } from "../../protocol/Kraddie";
import type { KraddieCompass } from "../../protocol/KraddieCompass";
import type { KraddieCommand } from "../../protocol/KraddieCommand";
import type { KraddieId } from "../../protocol/KraddieId";
import type { MemoryLine } from "../../protocol/MemoryLine";
import type { MemoryOwner } from "../../protocol/MemoryOwner";
import type { Switch } from "../../protocol/Switch";

export type KraddieAreaCommand = { area: "kraddie" } & KraddieCommand;

const AREA = "kraddie";

export function saveKraddieCommand(kraddie: Kraddie, replaced: KraddieId | null = null): KraddieAreaCommand {
  return { area: AREA, verb: "save", kraddie, replaced };
}

export function importKraddieCommand(kraddie: Kraddie, automations: readonly Automation[]): KraddieAreaCommand {
  return { area: AREA, verb: "import", kraddie, automations: [...automations] };
}

export function deleteKraddieCommand(kraddie: KraddieId): KraddieAreaCommand {
  return { area: AREA, verb: "delete", kraddie };
}

export function saveAutomationCommand(
  kraddie: KraddieId,
  automation: Automation,
  previous: AutomationKey | null = null,
): KraddieAreaCommand {
  return { area: AREA, verb: "save_automation", kraddie, automation, previous };
}

export function deleteAutomationCommand(automation: AutomationKey): KraddieAreaCommand {
  return { area: AREA, verb: "delete_automation", automation };
}

export function switchAutomationCommand(automation: AutomationKey, value: Switch): KraddieAreaCommand {
  return { area: AREA, verb: "switch_automation", automation, switch: value };
}

export function runAutomationCommand(automation: AutomationKey, prompt: string | null = null): KraddieAreaCommand {
  return { area: AREA, verb: "run", automation, prompt };
}

export function runKraddieCommand(kraddie: KraddieId, prompt: string | null = null): KraddieAreaCommand {
  return { area: AREA, verb: "run_kraddie", kraddie, prompt };
}

export function openKraddieChatCommand(kraddie: KraddieId, environment: EnvironmentName): KraddieAreaCommand {
  return { area: AREA, verb: "open_chat", kraddie, environment };
}

export function setKraddieCompassCommand(kraddie: KraddieId, compass: KraddieCompass): KraddieAreaCommand {
  return { area: AREA, verb: "set_compass", kraddie, compass };
}

export function rememberKraddieCommand(kraddie: KraddieId, text: string): KraddieAreaCommand {
  return { area: AREA, verb: "remember", kraddie, text };
}

export function reviseKraddieMemoryCommand(kraddie: KraddieId, line: MemoryLine, text: string): KraddieAreaCommand {
  return { area: AREA, verb: "revise_memory", kraddie, line, text };
}

export function forgetKraddieMemoryCommand(kraddie: KraddieId, line: MemoryLine): KraddieAreaCommand {
  return { area: AREA, verb: "forget_memory", kraddie, line };
}

export function resetKraddieConversationCommand(kraddie: KraddieId): KraddieAreaCommand {
  return { area: AREA, verb: "reset_conversation", kraddie };
}

export function shareKraddieMemoryCommand(reader: KraddieId, from: KraddieId, value: Switch): KraddieAreaCommand {
  return { area: AREA, verb: "share_memory", reader, from, switch: value };
}

export function reviseDigestCommand(owner: MemoryOwner, digest: DigestId, text: string): KraddieAreaCommand {
  return { area: AREA, verb: "revise_digest", owner, digest, text };
}

export function forgetDigestCommand(owner: MemoryOwner, digest: DigestId): KraddieAreaCommand {
  return { area: AREA, verb: "forget_digest", owner, digest };
}

export function recordDigestCommand(owner: MemoryOwner, draft: DigestDraft): KraddieAreaCommand {
  return { area: AREA, verb: "record_digest", owner, draft };
}

export function useNotesCommand(titles: readonly string[]): KraddieAreaCommand {
  return { area: AREA, verb: "use_notes", titles: [...titles] };
}
