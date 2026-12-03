import type { AgentRef } from "../protocol/AgentRef";
import type { KraddieRun } from "../protocol/KraddieRun";
import { interruptCommand, type ChatAreaCommand } from "./commands/chat";

export function runAgent(run: KraddieRun): AgentRef | undefined {
  if (!run.session) return undefined;
  return { environment: run.session.environment, terminal: run.session.terminal };
}

export function stopRunCommand(run: KraddieRun): ChatAreaCommand | undefined {
  const agent = runAgent(run);
  return agent ? interruptCommand(agent) : undefined;
}

export function runTranscriptCommand(
  run: KraddieRun,
  environment: string | undefined,
  from = 0,
): ChatAreaCommand | undefined {
  const resume = run.resume;
  const target = run.session?.environment ?? environment;
  if (!resume || !target) return undefined;
  return {
    area: "chat",
    verb: "transcript",
    environment: target,
    ask: { resume, from, first_look: from === 0 },
  };
}
