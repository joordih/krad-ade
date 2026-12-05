import { describe, expect, it } from "vitest";
import type { Skill } from "../../../protocol/Skill";
import {
  accepted,
  allowsSkillCall,
  entryLabels,
  matchingSkills,
  mentionText,
  needsChatSkills,
  resolveSkills,
  sharedSkillMessage,
  skillMessage,
  suggestTrigger,
  typedKey,
} from "./suggestions";

const repoSkills: Skill[] = [
  { name: "lint", description: "Check formatting", source: { from: "shared", file: "/repo/.agents/skills/lint/SKILL.md" } },
  { name: "review", description: "Review a PR", source: { from: "claude" } },
  { name: "code-review", description: "Deep review", source: { from: "shared", file: "/home/.agents/skills/code-review/SKILL.md" } },
];

describe("composer suggestions", () => {
  it("asks for files after an @ word and for skills after a / word, anywhere in the prompt", () => {
    expect(suggestTrigger("look at @src/ma", 15)).toEqual({ kind: "mention", start: 8, end: 15, query: "src/ma" });
    expect(suggestTrigger("then /rev", 9)).toEqual({ kind: "skill", start: 5, end: 9, query: "rev" });
    expect(suggestTrigger("plain words", 11)).toBeUndefined();
    expect(suggestTrigger("a@b", 3)).toBeUndefined();
  });

  it("replaces the word with the picked value and a trailing gap", () => {
    const trigger = { kind: "mention" as const, start: 8, end: 11, query: "sr" };
    expect(accepted("look at @sr now", trigger, mentionText("src", true))).toEqual({ text: "look at @src/  now", cursor: 14 });
    expect(accepted("/re", { kind: "skill", start: 0, end: 3, query: "re" }, "review")).toEqual({ text: "/review ", cursor: 8 });
  });

  it("types the key at the cursor, apart from the word before it", () => {
    expect(typedKey("hello", 5, "mention")).toEqual({ text: "hello @", cursor: 7 });
    expect(typedKey("", 0, "skill")).toEqual({ text: "/", cursor: 1 });
  });

  it("splits an entry into its name and folder and filters skills", () => {
    expect(entryLabels("src/ui/App.tsx")).toEqual({ name: "App.tsx", folder: "src/ui" });
    expect(entryLabels("README.md")).toEqual({ name: "README.md", folder: "" });
    const skills = [
      { name: "code-review", description: "Check everything" },
      { name: "review", description: "Review a PR" },
      { name: "init", description: "Write CLAUDE.md" },
    ];
    expect(matchingSkills(skills, "rev").map((skill) => skill.name)).toEqual(["review", "code-review"]);
    expect(matchingSkills(skills, "pr").map((skill) => skill.name)).toEqual(["review"]);
  });

  it("hides skills or commands disabled in settings, while ignoring disabled agents", () => {
    const settings = {
      disabled: [
        { kind: "skill" as const, name: "lint" },
        { kind: "command" as const, name: "review" },
        { kind: "agent" as const, name: "code-review" },
      ],
    };
    expect(allowsSkillCall(settings, "lint")).toBe(false);
    expect(allowsSkillCall(settings, "review")).toBe(false);
    expect(allowsSkillCall(settings, "code-review")).toBe(true);
    expect(matchingSkills(repoSkills, "", settings).map((skill) => skill.name)).toEqual(["code-review"]);
  });

  it("uses repo chat skills for Claude Code and as a fallback before another harness reports commands", () => {
    const offered = [{ name: "goal", description: "Run until done" }];
    expect(needsChatSkills("ClaudeCode", offered)).toBe(true);
    expect(needsChatSkills("Acp:antigravity", [])).toBe(true);
    expect(needsChatSkills("Acp:antigravity", offered)).toBe(false);

    expect(resolveSkills("ClaudeCode", offered, repoSkills)).toBe(repoSkills);
    expect(resolveSkills("Acp:antigravity", [], repoSkills)).toBe(repoSkills);
    expect(resolveSkills("Acp:antigravity", [], undefined)).toBeUndefined();
    expect(resolveSkills("Acp:antigravity", offered, repoSkills)).toEqual([
      { name: "goal", description: "Run until done", source: { from: "claude" } },
    ]);
  });

  it("rewrites a shared skill call into instructions for Claude Code only", () => {
    expect(sharedSkillMessage(" /lint the api folder", "/repo/.agents/skills/lint/SKILL.md")).toBe(
      "Use the skill defined in /repo/.agents/skills/lint/SKILL.md: read that file first and follow its instructions.\nArguments: the api folder",
    );
    expect(sharedSkillMessage("/lint", "/repo/.agents/skills/lint/SKILL.md")).toBe(
      "Use the skill defined in /repo/.agents/skills/lint/SKILL.md: read that file first and follow its instructions.",
    );
    expect(skillMessage("ClaudeCode", "/lint src/", repoSkills)).toContain("/repo/.agents/skills/lint/SKILL.md");
    expect(skillMessage("ClaudeCode", "/review", repoSkills)).toBe("/review");
    expect(skillMessage("Acp:antigravity", "/lint src/", repoSkills)).toBe("/lint src/");
    expect(skillMessage("ClaudeCode", "/lint src/", repoSkills, { disabled: [{ kind: "skill", name: "lint" }] })).toBe("/lint src/");
  });
});
