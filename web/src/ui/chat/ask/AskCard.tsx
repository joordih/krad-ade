import type { AcpPermissionOption } from "../../../protocol/AcpPermissionOption";
import type { ChatAsk } from "../../../protocol/ChatAsk";
import { answerAskCommand } from "../../../state/commands/chat";
import { AskFrame } from "./AskFrame";
import { acpOptions, askTitle, CANCEL_LABEL, DENIED_TEXT, linkHost, rejects } from "./askWording";
import { PermissionAsk } from "./PermissionAsk";
import { PlanAsk } from "./PlanAsk";
import { QuestionsAsk } from "./QuestionsAsk";
import { ToolDetails } from "./ToolDetails";
import type { Send } from "./types";

const DECLINE = "Decline";

function optionClass(option: AcpPermissionOption, first: boolean): string {
  if (rejects(option)) return "button quiet";
  return first && option.kind === "allow_once" ? "button primary" : "button";
}

export function AskCard({ ask, pending, send, wide, onStop }: { onStop?: () => void; ask: ChatAsk; pending: number; send: Send; wide: boolean }) {
  const { chat, kind } = ask;
  const props = { chat, ask: ask.ask, send, wide };
  const decline = () => send(answerAskCommand(chat, ask.ask, { deny: { message: DENIED_TEXT } }));

  function body() {
    if ("permission" in kind) return <PermissionAsk {...props} permission={kind.permission} canAllowAlways={ask.can_allow_always} />;
    if ("questions" in kind) {
      if (!kind.questions.length) return <button className="button" onClick={decline}>{DECLINE}</button>;
      return <QuestionsAsk {...props} questions={kind.questions} />;
    }
    if ("plan" in kind) return <PlanAsk {...props} plan={kind.plan.plan} />;
    if ("url" in kind) {
      const host = linkHost(kind.url.url);
      return (
        <>
          <div className="ask-box">
            <div className="ask-box-title">{`${kind.url.agent} is asking you to open a link.`}</div>
            <div className="ask-box-text">{kind.url.message}</div>
            {host && <strong>{`Host: ${host}`}</strong>}
            <pre>{kind.url.url}</pre>
          </div>
          <div className="choices">
            <button className="button" onClick={decline}>
              {DECLINE}
            </button>
          </div>
        </>
      );
    }
    const { tool } = kind.acp_permission;
    const options = acpOptions(kind.acp_permission.options, ask.can_allow_always);
    return (
      <>
        <ToolDetails summary={tool.summary || tool.name} edits={tool.edits ?? []} />
        <div className="choices">
          {options.map((option, index) => (
            <button
              key={option.id}
              className={optionClass(option, index === 0)}
              onClick={() => send(answerAskCommand(chat, ask.ask, { chosen: option.id }))}
            >
              {option.name}
            </button>
          ))}
          {!options.some(rejects) && (
            <button className="button quiet" onClick={decline}>
              {CANCEL_LABEL}
            </button>
          )}
        </div>
      </>
    );
  }

  return (
    <AskFrame title={askTitle(kind)} pending={pending} onStop={onStop}>
      {body()}
    </AskFrame>
  );
}
