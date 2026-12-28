import { expect, it } from "vitest";
import { landingQuestion } from "./landing";

it("asks about the project of the chat's folder, or about work in general without one", () => {
  expect(landingQuestion("/work/zirconite")).toBe("What should we work on in zirconite?");
  expect(landingQuestion(null)).toBe("What should we work on?");
});
