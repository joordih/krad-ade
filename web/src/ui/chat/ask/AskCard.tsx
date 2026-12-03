import type { ChatAsk } from "../../../protocol/ChatAsk";
import { answerAskCommand } from "../../../state/commands/chat";
import { toolQuestion, sortAcpOptions } from "./askWording";
import { PermissionAsk } from "./PermissionAsk";
import { PlanAsk } from "./PlanAsk";
import { QuestionsAsk } from "./QuestionsAsk";
import type { Send } from "./types";

export function AskCard({ ask, send, wide }: { ask: ChatAsk; send: Send; wide: boolean }) {
  const { chat, kind } = ask;
  const props = { chat, ask: ask.ask, send, wide };
  if ("permission" in kind) return <PermissionAsk {...props} permission={kind.permission} canAllowAlways={ask.can_allow_always} />;
  if ("questions" in kind) return <QuestionsAsk {...props} questions={kind.questions} />;
  if ("plan" in kind) return <PlanAsk {...props} plan={kind.plan.plan} />;
  const tool = kind.acp_permission.tool;
  const options = sortAcpOptions(kind.acp_permission.options);
  return (
    <div className="ask-card">
      <span className="title">{toolQuestion(tool.name, tool.kind)}</span>
      <pre>{tool.summary}</pre>
      <div className="choices">
        {options.map((option, index) => (
          <button
            key={option.id}
            className={index === 0 ? "button primary" : "button"}
            onClick={() => send(answerAskCommand(chat, ask.ask, { chosen: option.id }))}
          >
            {option.name}
          </button>
        ))}
      </div>
    </div>
  );
}
