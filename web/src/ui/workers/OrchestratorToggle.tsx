import type { AgentPreset } from "../../protocol/AgentPreset";
import type { Command } from "../../protocol/Command";
import type { ChatState } from "../../protocol/ChatState";
import type { EnvironmentData } from "../../protocol/EnvironmentData";
import type { Session } from "../../protocol/Session";
import { confirmDialog } from "../../state/dialogs";
import { dismissLeadCommand, makeLeadCommand } from "../../state/commands/workers";
import { leadEnding, ORCHESTRATOR_LABEL, STOP_CANCEL, STOP_CONFIRM } from "../../state/workers";
import { Icon } from "../primitives/Icon";

export async function toggleOrchestrator({
  environment,
  session,
  terminal,
  state,
  harness,
  canDrive,
  send,
}: {
  environment: EnvironmentData;
  session: Session;
  terminal: number;
  state: ChatState | undefined;
  harness: AgentPreset;
  canDrive: boolean;
  send: (command: Command) => void;
}): Promise<void> {
  if (!canDrive) return;
  const lead = session.lead;
  if (lead?.terminal !== terminal) {
    send(makeLeadCommand(environment.name, session.id, terminal, harness, state?.chosen_model ?? null));
    return;
  }
  const ending = leadEnding(environment, session, "dismiss");
  if (ending.working) {
    const confirmed = await confirmDialog({
      title: ending.title,
      detail: ending.warning ?? undefined,
      confirmLabel: STOP_CONFIRM,
      cancelLabel: STOP_CANCEL,
      tone: "destructive",
    });
    if (!confirmed) return;
  }
  send(dismissLeadCommand(environment.name, session.id));
}

export function OrchestratorToggle({
  environment,
  session,
  terminal,
  state,
  harness,
  canDrive,
  send,
}: {
  environment: EnvironmentData;
  session: Session;
  terminal: number;
  state: ChatState | undefined;
  harness: AgentPreset;
  canDrive: boolean;
  send: (command: Command) => void;
}) {
  const active = session.lead?.terminal === terminal;
  return (
    <div className="control">
      <button
        className={active ? "control-pill on" : "control-pill"}
        aria-pressed={active}
        disabled={!canDrive}
        title={active ? "Stop leading this session" : "Lead this session and start workers"}
        onClick={() => void toggleOrchestrator({ environment, session, terminal, state, harness, canDrive, send })}
      >
        <Icon name="crown" size="xs" tone={active ? "accent" : "muted"} />
        <span className="control-label">{ORCHESTRATOR_LABEL}</span>
      </button>
    </div>
  );
}
