import { describe, expect, it } from "vitest";
import type { Question } from "../../../protocol/Question";
import { answersComplete, nextStep, offeredOptions, ownAnswer, pickedAnswers, setOwnAnswer, togglePick } from "./questions";

function question(text: string, multiSelect: boolean): Question {
  return { question: text, header: null, options: [{ label: "a", description: null }, { label: "b", description: null }], multiSelect };
}

describe("question picks", () => {
  it("keeps one pick for a single choice and toggles picks for a multi choice", () => {
    const single = question("one?", false);
    const multi = question("many?", true);
    let picks = togglePick(togglePick({}, single, "a"), single, "b");
    expect(picks["one?"]).toEqual(["b"]);
    picks = togglePick(togglePick(picks, multi, "a"), multi, "b");
    expect(picks["many?"]).toEqual(["a", "b"]);
    expect(togglePick(picks, multi, "a")["many?"]).toEqual(["b"]);
  });

  it("answers only once every question has a pick", () => {
    const questions = [question("one?", false), question("two?", false)];
    expect(answersComplete(pickedAnswers(questions, { "one?": ["a"] }))).toBe(false);
    expect(answersComplete(pickedAnswers(questions, { "one?": ["a"], "two?": ["b"] }))).toBe(true);
  });

  it("filters the Other row and keeps a typed own answer", () => {
    const asked: Question = {
      question: "which?",
      header: null,
      options: [
        { label: "a", description: null },
        { label: "Other…", description: null },
      ],
      multiSelect: false,
    };
    expect(offeredOptions(asked).map((option) => option.label)).toEqual(["a"]);
    const picks = setOwnAnswer({}, asked, "my own answer");
    expect(picks["which?"]).toEqual(["my own answer"]);
    expect(ownAnswer(picks, asked)).toBe("my own answer");
    expect(ownAnswer({ "which?": ["a"] }, asked)).toBeNull();
  });

  it("advances through questions and jumps to the first unanswered one", () => {
    const questions = [question("one?", false), question("two?", false), question("three?", false)];
    expect(nextStep(questions, {}, 0)).toBe(1);
    expect(nextStep(questions, { "one?": ["a"] }, 1)).toBe(2);
    expect(nextStep(questions, { "one?": ["a"], "three?": ["a"] }, 2)).toBe(1);
    expect(nextStep(questions, { "one?": ["a"], "two?": ["a"], "three?": ["a"] }, 2)).toBeNull();
  });
});
