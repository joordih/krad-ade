import type { Command } from "../protocol/Command";
import type { HostPrompt } from "../protocol/HostPrompt";
import type { PendingPrompt } from "../protocol/PendingPrompt";
import type { PromptAsker } from "../protocol/PromptAsker";
import type { PromptReply } from "../protocol/PromptReply";
import type { PromptSpec } from "../protocol/PromptSpec";
import type { Snapshot } from "../protocol/Snapshot";

export type Prompts = { asked: PendingPrompt[]; signIns: HostPrompt[] };

export const EMPTY_PROMPTS: Prompts = { asked: [], signIns: [] };

const TRUSTED_ANSWER = "yes";
const ASKED_BY_AGENT = "Asked by agent";
const ASKED_BY_EXTENSION = "Asked by the extension";
const ASKED_BY_AUTOMATION = "Asked by the automation";
const ASKED_BY_APP = "Asked by Krad ADE";
const SIGN_IN_TO = "Sign in to";
const GIT_SIGN_IN = "Git asks you to sign in";
const SIGN_IN = "Sign in";

export function promptsFromSnapshot(snapshot: Snapshot): Prompts {
  return { asked: snapshot.hosts?.asked ?? [], signIns: snapshot.hosts?.prompts ?? [] };
}

export function promptRaised(prompts: Prompts, pending: PendingPrompt): Prompts {
  if (prompts.asked.some((known) => known.prompt === pending.prompt)) return prompts;
  return { ...prompts, asked: [...prompts.asked, pending] };
}

export function promptEnded(prompts: Prompts, prompt: number): Prompts {
  return { ...prompts, asked: prompts.asked.filter((known) => known.prompt !== prompt) };
}

export function signInAsked(prompts: Prompts, asked: HostPrompt): Prompts {
  if (prompts.signIns.some((known) => known.prompt === asked.prompt)) return prompts;
  return { ...prompts, signIns: [...prompts.signIns, asked] };
}

export function signInSettled(prompts: Prompts, prompt: number): Prompts {
  return { ...prompts, signIns: prompts.signIns.filter((known) => known.prompt !== prompt) };
}

export function isSecret(spec: PromptSpec): boolean {
  return spec.form === "text" && spec.secret;
}

export function promptAnswerCommand(pending: PendingPrompt, reply: PromptReply): Command {
  const verb = isSecret(pending.spec) ? "answer_secret" : "answer";
  return { area: "prompt", verb, prompt: pending.prompt, reply };
}

export function promptCancelCommand(prompt: number): Command {
  return { area: "prompt", verb: "cancel", prompt };
}

export function signInAnswerCommand(asked: HostPrompt, typed: string | null): Command {
  const answer = typed === null ? null : asked.kind === "confirm" ? TRUSTED_ANSWER : typed;
  return { area: "host", verb: "answer_prompt", prompt: asked.prompt, answer };
}

export function askedBy(asker: PromptAsker): string {
  switch (asker.asker) {
    case "agent":
      return `${ASKED_BY_AGENT} #${asker.terminal} (${asker.environment})`;
    case "extension":
      return `${ASKED_BY_EXTENSION} ${asker.extension}`;
    case "automation":
      return `${ASKED_BY_AUTOMATION} ${asker.kraddie}/${asker.automation}`;
    default:
      return ASKED_BY_APP;
  }
}

export function signInTitle(asker: PromptAsker): string {
  switch (asker.asker) {
    case "host":
      return `${SIGN_IN_TO} ${asker.destination}`;
    case "git":
      return GIT_SIGN_IN;
    default:
      return SIGN_IN;
  }
}
