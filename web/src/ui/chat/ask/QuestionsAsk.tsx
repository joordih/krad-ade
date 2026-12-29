import { useState } from "react";
import type { Question } from "../../../protocol/Question";
import { answerAskCommand, answerQuestionCommand } from "../../../state/commands/chat";
import { Mark } from "../marks";
import {
  CUSTOM_ANSWER_PLACEHOLDER,
  DENIED_TEXT,
  OTHER_LABEL,
  OTHER_PLACEHOLDER,
  REASON_PLACEHOLDER,
} from "./askWording";
import { NoteField } from "./NoteField";
import {
  answersComplete,
  nextStep,
  offeredOptions,
  ownAnswer,
  pickedAnswers,
  setOwnAnswer,
  togglePick,
  type Picks,
} from "./questions";
import type { AskProps } from "./types";

type Note = "deny" | "other" | null;

export function QuestionsAsk({ chat, ask, send, wide, questions }: AskProps & { questions: Question[] }) {
  const [picks, setPicks] = useState<Picks>({});
  const [step, setStep] = useState(0);
  const [note, setNote] = useState<Note>(null);
  const count = questions.length;
  if (count === 0) return null;
  const at = Math.min(step, count - 1);
  const question = questions[at];
  if (!question) return null;
  const picked = picks[question.question] ?? [];
  const offered = offeredOptions(question);
  const own = ownAnswer(picks, question);
  const answers = pickedAnswers(questions, picks);
  const current = question;

  function pick(label: string) {
    const next = togglePick(picks, current, label);
    setPicks(next);
    if (!current.multiSelect && at + 1 < count) setStep(at + 1);
  }

  function advance() {
    const next = nextStep(questions, picks, at);
    if (next == null) {
      if (answersComplete(answers)) send(answerQuestionCommand(chat, ask, answers));
      return;
    }
    setStep(next);
  }

  return (
    <>
      {question.header && <div className="ask-detail">{question.header}</div>}
      <div className="ask-question">
        <span className="ask-question-text">{question.question}</span>
        {count > 1 && <span className="ask-count">{`${at + 1} of ${count}`}</span>}
      </div>
      <div className="question-options">
        {offered.map((option) => (
          <button
            key={option.label}
            className={picked.includes(option.label) ? "question-option picked" : "question-option"}
            aria-pressed={picked.includes(option.label)}
            onClick={() => pick(option.label)}
          >
            <span className={question.multiSelect ? "option-mark check" : "option-mark"}>
              {question.multiSelect && picked.includes(option.label) && <Mark name="check" />}
            </span>
            <span className="option-text">
              <span>{option.label}</span>
              {option.description && <span className="option-detail">{option.description}</span>}
            </span>
          </button>
        ))}
        <button className={own ? "question-option picked" : "question-option"} aria-pressed={own !== null} onClick={() => setNote("other")}>
          <span className="option-mark bare">
            <Mark name="add" />
          </span>
          <span className="option-text">
            <span>{OTHER_LABEL}</span>
            <span className="option-detail">{own ?? CUSTOM_ANSWER_PLACEHOLDER}</span>
          </span>
        </button>
      </div>
      {note === "other" && (
        <NoteField
          placeholder={OTHER_PLACEHOLDER}
          wide={wide}
          onCancel={() => setNote(null)}
          onSend={(text) => {
            setPicks(setOwnAnswer(picks, question, text));
            setNote(null);
          }}
        />
      )}
      {note === "deny" && (
        <NoteField
          placeholder={REASON_PLACEHOLDER}
          wide={wide}
          onCancel={() => setNote(null)}
          onSend={(text) => {
            setNote(null);
            send(answerAskCommand(chat, ask, { deny: { message: text || DENIED_TEXT } }));
          }}
        />
      )}
      <div className="choices question-actions">
        <button className="button quiet" title="Skip the questions" onClick={() => setNote("deny")}>
          Skip
        </button>
        {at > 0 && (
          <button className="button" onClick={() => setStep(at - 1)}>
            Back
          </button>
        )}
        <button className="button primary" onClick={advance}>
          {at + 1 === count ? "Submit" : "Next"}
        </button>
      </div>
    </>
  );
}
