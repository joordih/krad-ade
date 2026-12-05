export type NoteFormat =
  | "bold"
  | "italic"
  | "strike"
  | "code"
  | "heading"
  | "bullet"
  | "number"
  | "task"
  | "quote"
  | "link"
  | "code_block"
  | "divider";

export type TextEdit = { text: string; start: number; end: number };

export const FORMAT_PLACEHOLDER = "text";
export const LINK_PLACEHOLDER = "url";

function wrap(text: string, start: number, end: number, before: string, after: string): TextEdit {
  const chosen = text.slice(start, end) || FORMAT_PLACEHOLDER;
  const next = `${text.slice(0, start)}${before}${chosen}${after}${text.slice(end)}`;
  return { text: next, start: start + before.length, end: start + before.length + chosen.length };
}

function prefixLines(text: string, start: number, end: number, prefix: string): TextEdit {
  const from = text.lastIndexOf("\n", Math.max(0, start - 1)) + 1;
  const lineEnd = text.indexOf("\n", end);
  const to = lineEnd < 0 ? text.length : lineEnd;
  const block = text
    .slice(from, to)
    .split("\n")
    .map((line) => `${prefix}${line}`)
    .join("\n");
  return { text: `${text.slice(0, from)}${block}${text.slice(to)}`, start: from, end: from + block.length };
}

export function insertSnippet(text: string, start: number, end: number, snippet: string): TextEdit {
  const at = Math.max(0, Math.min(start, text.length));
  const finish = Math.max(at, Math.min(end, text.length));
  return { text: `${text.slice(0, at)}${snippet}${text.slice(finish)}`, start: at + snippet.length, end: at + snippet.length };
}

export function applyFormat(text: string, start: number, end: number, format: NoteFormat): TextEdit {
  switch (format) {
    case "bold":
      return wrap(text, start, end, "**", "**");
    case "italic":
      return wrap(text, start, end, "*", "*");
    case "strike":
      return wrap(text, start, end, "~~", "~~");
    case "code":
      return wrap(text, start, end, "`", "`");
    case "heading":
      return prefixLines(text, start, end, "## ");
    case "bullet":
      return prefixLines(text, start, end, "- ");
    case "number":
      return prefixLines(text, start, end, "1. ");
    case "task":
      return prefixLines(text, start, end, "- [ ] ");
    case "quote":
      return prefixLines(text, start, end, "> ");
    case "code_block":
      return wrap(text, start, end, "```\n", "\n```");
    case "divider":
      return insertSnippet(text, start, end, "\n---\n");
    case "link": {
      const chosen = text.slice(start, end) || FORMAT_PLACEHOLDER;
      const inserted = `[${chosen}](${LINK_PLACEHOLDER})`;
      const urlStart = start + chosen.length + 3;
      return {
        text: `${text.slice(0, start)}${inserted}${text.slice(end)}`,
        start: urlStart,
        end: urlStart + LINK_PLACEHOLDER.length,
      };
    }
  }
}

export function attachmentLink(notePath: string, attachmentPath: string): string {
  const depth = notePath.split("/").length - 1;
  const relative = `${"../".repeat(depth)}${attachmentPath.replace(/ /g, "%20")}`;
  return `![](${relative})`;
}

export function attachmentParts(name: string): { stem: string; extension: string } | undefined {
  const leaf = name.slice(name.lastIndexOf("/") + 1);
  const dot = leaf.lastIndexOf(".");
  const stem = dot <= 0 ? leaf : leaf.slice(0, dot);
  if (stem === "") return undefined;
  return { stem, extension: dot <= 0 ? "" : leaf.slice(dot + 1) };
}
