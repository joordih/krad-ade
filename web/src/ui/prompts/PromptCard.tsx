import { useState } from "react";
import type { Command } from "../../protocol/Command";
import type { HostPrompt } from "../../protocol/HostPrompt";
import type { PendingPrompt } from "../../protocol/PendingPrompt";
import {
  askedBy,
  isSecret,
  promptAnswerCommand,
  promptCancelCommand,
  signInAnswerCommand,
  signInTitle,
  type Prompts,
} from "../../state/prompts";

const CANCEL = "Cancel";
const ANSWER = "Answer";
const CONFIRM = "Confirm";
const SIGN_IN = "Sign in";
const TRUST = "Trust and connect";
const OTHER_PLACEHOLDER = "Or write your own answer";
const TEXT_PLACEHOLDER = "Type your answer";

function AskedPrompt({ pending, send }: { pending: PendingPrompt; send: (command: Command) => void }) {
  const [typed, setTyped] = useState(pending.spec.form === "text" ? (pending.spec.value ?? "") : "");
  const [picked, setPicked] = useState<string[]>([]);
  const spec = pending.spec;
  const answer = (reply: Parameters<typeof promptAnswerCommand>[1]) => send(promptAnswerCommand(pending, reply));
  const typing = spec.form === "text" || (spec.form === "choice" && spec.allow_other);
  const submit = () => {
    if (spec.form === "text") answer({ reply: "text", text: typed });
    else if (spec.form === "multi") answer({ reply: "picked", ids: picked });
    else answer({ reply: "other", text: typed });
  };
  return (
    <div className="ask-card prompt-card" role="dialog" aria-label={spec.title}>
      <span className="title">{spec.title}</span>
      {spec.detail && <p>{spec.detail}</p>}
      <span className="muted">{askedBy(spec)}</span>
      {spec.form !== "text" && (
        <div className="choices">
          {spec.items.map((item) => {
            const chosen = picked.includes(item.id);
            return (
              <button
                key={item.id}
                className={`button ${chosen ? "primary" : ""}`}
                onClick={() =>
                  spec.form === "multi"
                    ? setPicked(chosen ? picked.filter((id) => id !== item.id) : [...picked, item.id])
                    : answer({ reply: "chosen", id: item.id })
                }
              >
                {item.title ?? item.id}
              </button>
            );
          })}
        </div>
      )}
      {typing && (
        <input
          type={isSecret(spec) ? "password" : "text"}
          value={typed}
          placeholder={spec.form === "text" ? (spec.placeholder ?? TEXT_PLACEHOLDER) : OTHER_PLACEHOLDER}
          onChange={(event) => setTyped(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") submit();
          }}
        />
      )}
      <div className="choices">
        <button className="button" onClick={() => send(promptCancelCommand(pending.prompt))}>
          {CANCEL}
        </button>
        {(typing || spec.form === "multi") && (
          <button className="button primary" onClick={submit}>
            {spec.form === "multi" ? CONFIRM : ANSWER}
          </button>
        )}
      </div>
    </div>
  );
}

function SignInPrompt({ asked, send }: { asked: HostPrompt; send: (command: Command) => void }) {
  const [typed, setTyped] = useState("");
  const secret = asked.kind === "secret";
  return (
    <div className="ask-card prompt-card" role="dialog" aria-label={signInTitle(asked.asker)}>
      <span className="title">{signInTitle(asked.asker)}</span>
      <p>{asked.text.trim()}</p>
      {secret && (
        <input
          type="password"
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") send(signInAnswerCommand(asked, typed));
          }}
        />
      )}
      <div className="choices">
        <button className="button" onClick={() => send(signInAnswerCommand(asked, null))}>
          {CANCEL}
        </button>
        <button className="button primary" onClick={() => send(signInAnswerCommand(asked, typed))}>
          {secret ? SIGN_IN : TRUST}
        </button>
      </div>
    </div>
  );
}

export function PromptCard({ prompts, send }: { prompts: Prompts; send: (command: Command) => void }) {
  const asked = prompts.asked[0];
  if (asked) return <AskedPrompt key={asked.prompt} pending={asked} send={send} />;
  const signIn = prompts.signIns[0];
  if (signIn) return <SignInPrompt key={`sign-in-${signIn.prompt}`} asked={signIn} send={send} />;
  return null;
}
