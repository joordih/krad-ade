import { describe, expect, it } from "vitest";
import type { KraddieRun } from "../protocol/KraddieRun";
import { runAgent, runTranscriptCommand, stopRunCommand } from "./kraddieRuns";

const run = {
  id: 1,
  started: { secs_since_epoch: 1, nanos_since_epoch: 0 },
  wake: { kind: "manual" },
  outcome: { kind: "working" },
  session: { environment: "Local", session: 1, terminal: 4 },
  resume: "resume-1",
} as KraddieRun;

describe("kraddie runs", () => {
  it("stops a live run through its chat", () => {
    expect(runAgent(run)).toEqual({ environment: "Local", terminal: 4 });
    expect(stopRunCommand(run)).toEqual({ area: "chat", verb: "interrupt", chat: { environment: "Local", terminal: 4 } });
    expect(stopRunCommand({ ...run, session: null })).toBeUndefined();
  });

  it("asks for a run transcript", () => {
    expect(runTranscriptCommand(run, "Other", 10)).toEqual({
      area: "chat",
      verb: "transcript",
      environment: "Local",
      ask: { resume: "resume-1", from: 10, first_look: false },
    });
    const fallback = runTranscriptCommand({ ...run, session: null }, "Local");
    expect(fallback?.verb).toBe("transcript");
    if (fallback?.verb === "transcript") expect(fallback.ask.first_look).toBe(true);
    expect(runTranscriptCommand({ ...run, session: null }, undefined)).toBeUndefined();
    expect(runTranscriptCommand({ ...run, resume: null }, "Local")).toBeUndefined();
  });
});
