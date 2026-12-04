import { describe, expect, it } from "vitest";
import type { Automation } from "../../protocol/Automation";
import type { AutomationKey } from "../../protocol/AutomationKey";
import type { DigestDraft } from "../../protocol/DigestDraft";
import type { Kraddie } from "../../protocol/Kraddie";
import {
  deleteAutomationCommand,
  deleteKraddieCommand,
  forgetDigestCommand,
  forgetKraddieMemoryCommand,
  importKraddieCommand,
  openKraddieChatCommand,
  recordDigestCommand,
  rememberKraddieCommand,
  resetKraddieConversationCommand,
  reviseDigestCommand,
  reviseKraddieMemoryCommand,
  runAutomationCommand,
  runKraddieCommand,
  saveAutomationCommand,
  saveKraddieCommand,
  setKraddieCompassCommand,
  shareKraddieMemoryCommand,
  switchAutomationCommand,
  useNotesCommand,
} from "./kraddies";

const kraddie: Kraddie = {
  name: "Fable",
  design: { style: "kraken", palette: [], layers: [], moods: {} as Kraddie["design"]["moods"] },
  harness: "ClaudeCode",
  switch: "on",
};

const automation: Automation = {
  id: 3,
  name: "Nightly sweep",
  switch: "on",
  triggers: [],
  instructions: "Sweep",
  session: { working_copy: "this_repo", conversation: "start_fresh" },
  catch_up: "off",
};

const key: AutomationKey = { kraddie: "fable", automation: 3 };

const draft: DigestDraft = {
  chat: { environment: "main", session: 1, terminal: 2, title: "Refunds" },
  facts: ["Refunds fail on Safari"],
  covered: 4,
  written: { secs_since_epoch: 1, nanos_since_epoch: 0 },
};

describe("Kraddie commands", () => {
  it("saves, imports and deletes Kraddies", () => {
    expect(saveKraddieCommand(kraddie)).toEqual({ area: "kraddie", verb: "save", kraddie, replaced: null });
    expect(saveKraddieCommand(kraddie, "old")).toEqual({ area: "kraddie", verb: "save", kraddie, replaced: "old" });
    expect(importKraddieCommand(kraddie, [automation])).toEqual({
      area: "kraddie",
      verb: "import",
      kraddie,
      automations: [automation],
    });
    expect(deleteKraddieCommand("fable")).toEqual({ area: "kraddie", verb: "delete", kraddie: "fable" });
  });

  it("saves, deletes, switches and runs automations", () => {
    expect(saveAutomationCommand("fable", automation)).toEqual({
      area: "kraddie",
      verb: "save_automation",
      kraddie: "fable",
      automation,
      previous: null,
    });
    expect(saveAutomationCommand("fable", automation, key)).toMatchObject({ previous: key });
    expect(deleteAutomationCommand(key)).toEqual({ area: "kraddie", verb: "delete_automation", automation: key });
    expect(switchAutomationCommand(key, "off")).toEqual({
      area: "kraddie",
      verb: "switch_automation",
      automation: key,
      switch: "off",
    });
    expect(runAutomationCommand(key)).toEqual({ area: "kraddie", verb: "run", automation: key, prompt: null });
    expect(runAutomationCommand(key, "only the tests")).toMatchObject({ prompt: "only the tests" });
    expect(runKraddieCommand("fable", "go")).toEqual({ area: "kraddie", verb: "run_kraddie", kraddie: "fable", prompt: "go" });
    expect(openKraddieChatCommand("fable", "main")).toEqual({
      area: "kraddie",
      verb: "open_chat",
      kraddie: "fable",
      environment: "main",
    });
  });

  it("edits the mind: compass, keepsakes and sharing", () => {
    expect(setKraddieCompassCommand("fable", "# Compass")).toEqual({
      area: "kraddie",
      verb: "set_compass",
      kraddie: "fable",
      compass: "# Compass",
    });
    expect(rememberKraddieCommand("fable", "Keep it")).toMatchObject({ verb: "remember", text: "Keep it" });
    expect(reviseKraddieMemoryCommand("fable", { index: 1, text: "was" }, "now")).toEqual({
      area: "kraddie",
      verb: "revise_memory",
      kraddie: "fable",
      line: { index: 1, text: "was" },
      text: "now",
    });
    expect(forgetKraddieMemoryCommand("fable", { index: 1, text: "was" })).toMatchObject({ verb: "forget_memory" });
    expect(resetKraddieConversationCommand("fable")).toEqual({
      area: "kraddie",
      verb: "reset_conversation",
      kraddie: "fable",
    });
    expect(shareKraddieMemoryCommand("fable", "sable", "on")).toEqual({
      area: "kraddie",
      verb: "share_memory",
      reader: "fable",
      from: "sable",
      switch: "on",
    });
  });

  it("edits chat digests and passes notes", () => {
    const owner = { kraddie: "fable" } as const;
    expect(reviseDigestCommand(owner, 4, "line")).toEqual({
      area: "kraddie",
      verb: "revise_digest",
      owner,
      digest: 4,
      text: "line",
    });
    expect(forgetDigestCommand(owner, 4)).toEqual({ area: "kraddie", verb: "forget_digest", owner, digest: 4 });
    expect(recordDigestCommand("ordinary", draft)).toEqual({
      area: "kraddie",
      verb: "record_digest",
      owner: "ordinary",
      draft,
    });
    expect(useNotesCommand(["one", "two"])).toEqual({ area: "kraddie", verb: "use_notes", titles: ["one", "two"] });
  });
});
