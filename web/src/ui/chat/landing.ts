import { baseName } from "../../state/paths";

const QUESTION = "What should we work on";

export function landingQuestion(root: string | null): string {
  const project = root === null ? "" : baseName(root);
  return project ? `${QUESTION} in ${project}?` : `${QUESTION}?`;
}
