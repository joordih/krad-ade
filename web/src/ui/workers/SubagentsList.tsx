import { chatKey } from "../../state/chats";
import { harnessIcon, harnessTone } from "../../state/harnesses";
import { Icon } from "../primitives/Icon";
import { isActive, subagentAge, subagentTook, type Subagent } from "./subagents";

const EMPTY = "No subagents yet";
const EMPTY_HINT = "Ask for one in the chat and name its harness and model.";
const SEPARATOR = " · ";
const UNKNOWN_ICON = "workflow-square-10";

function joined(parts: readonly (string | undefined)[]): string {
  return parts.filter(Boolean).join(SEPARATOR);
}

export function SubagentLogo({ agent }: { agent: Pick<Subagent, "harness" | "kind"> }) {
  return (
    <span className="subagent-logo" aria-hidden="true">
      <Icon
        name={agent.harness ? harnessIcon(agent.harness) : UNKNOWN_ICON}
        size="sm"
        tone={agent.harness ? harnessTone(agent.harness) : "muted"}
      />
      <span className={`subagent-dot ${agent.kind}`} />
    </span>
  );
}

function SubagentRow({ agent, now, onOpen }: { agent: Subagent; now: number; onOpen: (agent: Subagent) => void }) {
  const took = subagentTook(agent, now);
  const age = subagentAge(agent, now);
  const settled = agent.kind === "done";
  return (
    <li>
      <button
        type="button"
        className="subagent-row"
        title={joined([agent.title, agent.setup, agent.status, took])}
        onClick={() => onOpen(agent)}
      >
        <SubagentLogo agent={agent} />
        <span className="subagent-text">
          <span className="subagent-line">
            <span className="subagent-title">{agent.title}</span>
            <span className="subagent-time">
              {(!settled || !took) && <span className={`subagent-status ${agent.kind}`}>{agent.status}</span>}
              {!settled && took && SEPARATOR}
              {took}
            </span>
          </span>
          <span className="subagent-line">
            <span className="subagent-detail">{joined([agent.setup, agent.line])}</span>
            {!isActive(agent) && age && <span className="subagent-time">{age}</span>}
          </span>
        </span>
      </button>
    </li>
  );
}

export function SubagentsList({
  agents,
  now,
  onOpen,
}: {
  agents: readonly Subagent[];
  now: number;
  onOpen: (agent: Subagent) => void;
}) {
  if (agents.length === 0)
    return (
      <div className="subagents-empty">
        <strong>{EMPTY}</strong>
        <span>{EMPTY_HINT}</span>
      </div>
    );
  return (
    <ul className="subagents-list">
      {agents.map((agent) => (
        <SubagentRow key={chatKey(agent.chat)} agent={agent} now={now} onOpen={onOpen} />
      ))}
    </ul>
  );
}
