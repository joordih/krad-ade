import type { PickedAnswer } from "../../../protocol/PickedAnswer";
import type { Question } from "../../../protocol/Question";
import { isOtherLabel } from "./askWording";

export type Picks = Record<string, string[]>;

export function offeredOptions(question: Question): Question["options"] {
  return question.options.filter((option) => !isOtherLabel(option.label));
}

export function togglePick(picks: Picks, question: Question, label: string): Picks {
  const known = picks[question.question] ?? [];
  if (!question.multiSelect) return { ...picks, [question.question]: [label] };
  const next = known.includes(label) ? known.filter((kept) => kept !== label) : [...known, label];
  return { ...picks, [question.question]: next };
}

export function ownAnswer(picks: Picks, question: Question): string | null {
  const picked = picks[question.question] ?? [];
  const offered = new Set(offeredOptions(question).map((option) => option.label));
  const own = picked.find((label) => !offered.has(label));
  return own ?? null;
}

export function setOwnAnswer(picks: Picks, question: Question, text: string): Picks {
  const answer = text.trim();
  if (answer === "") return picks;
  if (!question.multiSelect) return { ...picks, [question.question]: [answer] };
  const known = (picks[question.question] ?? []).filter((label) => offeredOptions(question).some((option) => option.label === label));
  return { ...picks, [question.question]: [...known, answer] };
}

export function pickedAnswers(questions: readonly Question[], picks: Picks): PickedAnswer[] {
  return questions.map((question) => ({ question: question.question, labels: picks[question.question] ?? [] }));
}

export function answersComplete(answers: readonly PickedAnswer[]): boolean {
  return answers.every((answer) => answer.labels.length > 0);
}

export function nextStep(questions: readonly Question[], picks: Picks, step: number): number | null {
  if (questions.length === 0) return null;
  if (step + 1 < questions.length) return step + 1;
  const unanswered = questions.findIndex((question) => (picks[question.question] ?? []).length === 0);
  return unanswered >= 0 ? unanswered : null;
}
