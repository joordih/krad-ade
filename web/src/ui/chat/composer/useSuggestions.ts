import { useEffect, useRef, useState } from "react";
import type { AgentPreset } from "../../../protocol/AgentPreset";
import type { CommandOffer } from "../../../protocol/CommandOffer";
import type { IndexEntry } from "../../../protocol/IndexEntry";
import type { Skill } from "../../../protocol/Skill";
import type { SkillSettings } from "../../../protocol/SkillSettings";
import { chatSkillsCommand, mentionsCommand } from "../../../state/commands/chat";
import type { AppStore, RuntimeKey } from "../../../state/store";
import { warn } from "../../primitives/send";
import { matchingSkills, needsChatSkills, resolveSkills, suggestTrigger, type SuggestTrigger } from "./suggestions";

export type Suggestion = { kind: "entry"; entry: IndexEntry } | { kind: "skill"; skill: Skill };

export type Suggested = { trigger: SuggestTrigger; rows: Suggestion[] | undefined; selected: number };

export function useSuggestions({
  store,
  runtime,
  environment,
  root,
  harness,
  commands,
  skillSettings,
  text,
  cursor,
}: {
  store: AppStore;
  runtime: RuntimeKey;
  environment: string;
  root: string | null;
  harness: AgentPreset | undefined;
  commands: readonly CommandOffer[];
  skillSettings: SkillSettings | undefined;
  text: string;
  cursor: number;
}) {
  const [dismissed, setDismissed] = useState<string>();
  const [entries, setEntries] = useState<{ query: string; found: IndexEntry[] }>();
  const [chatSkills, setChatSkills] = useState<{ scope: string; found: Skill[] }>();
  const [selected, setSelected] = useState(0);
  const asked = useRef<string>(undefined);
  const askedSkills = useRef(0);
  const trigger = suggestTrigger(text, cursor);
  const key = trigger ? `${trigger.kind}/${trigger.start}` : undefined;
  const open = trigger && key !== dismissed && (trigger.kind === "skill" || root !== null) ? trigger : undefined;
  const query = open?.kind === "mention" ? open.query : undefined;
  const scope = `${runtime}\0${environment}\0${root ?? ""}`;
  const skillOpen = open?.kind === "skill" ? key : undefined;
  const wantSkills = skillOpen !== undefined && needsChatSkills(harness, commands);

  useEffect(() => {
    if (dismissed !== undefined && key !== dismissed) setDismissed(undefined);
  }, [key, dismissed]);

  useEffect(() => {
    if (query === undefined || root === null) return;
    asked.current = query;
    store
      .ask(runtime, mentionsCommand(environment, root, query))
      .then((answer) => {
        if (answer.kind === "mentions" && asked.current === query) setEntries({ query, found: answer.entries });
      })
      .catch(warn);
  }, [store, runtime, environment, root, query]);

  useEffect(() => {
    if (!wantSkills) return;
    const ticket = (askedSkills.current += 1);
    store
      .ask(runtime, chatSkillsCommand(environment, root))
      .then((answer) => {
        if (askedSkills.current !== ticket) return;
        if (answer.kind === "chat_skills") {
          setChatSkills({ scope, found: answer.skills });
          return;
        }
        setChatSkills((known) => (known?.scope === scope ? known : { scope, found: [] }));
      })
      .catch((error) => {
        warn(error);
        if (askedSkills.current !== ticket) return;
        setChatSkills((known) => (known?.scope === scope ? known : { scope, found: [] }));
      });
  }, [store, runtime, environment, root, scope, wantSkills, skillOpen]);

  useEffect(() => setSelected(0), [key, open?.query]);

  const scopedSkills = chatSkills?.scope === scope ? chatSkills.found : undefined;
  const availableSkills = resolveSkills(harness, commands, scopedSkills);

  const rows: Suggestion[] | undefined = !open
    ? undefined
    : open.kind === "skill"
      ? availableSkills
        ? matchingSkills(availableSkills, open.query, skillSettings).map((skill) => ({ kind: "skill", skill }))
        : undefined
      : entries?.query === open.query
        ? entries.found.map((entry) => ({ kind: "entry", entry }))
        : undefined;

  const suggested: Suggested | undefined = open ? { trigger: open, rows, selected } : undefined;
  const count = rows?.length ?? 0;
  return {
    suggested,
    chatSkills: scopedSkills,
    move: (down: boolean) => {
      if (count > 0) setSelected((at) => (at + (down ? 1 : count - 1)) % count);
    },
    select: setSelected,
    dismiss: () => setDismissed(key),
  };
}
