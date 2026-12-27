import { LANGUAGE_LOADERS, languageFor } from "../../highlight/languages";

type SourceNode = {
  type: string;
  value?: string;
  properties?: Record<string, unknown>;
  children?: readonly SourceNode[];
  position?: { start: { offset?: number }; end: { offset?: number } };
};

export type FencedCode = { language: string; code: string };

const LANGUAGE_CLASS = "language-";
const PLAIN_CODE = "text";
const WEB_LINK = /^https?:\/\//i;

function textOf(node: SourceNode): string {
  return node.value ?? (node.children ?? []).map(textOf).join("");
}

export function fencedCode(pre: SourceNode | undefined): FencedCode {
  const code = pre?.children?.[0];
  const classes = code?.properties?.className;
  const named = Array.isArray(classes) ? classes.map(String).find((name) => name.startsWith(LANGUAGE_CLASS)) : undefined;
  return {
    language: named?.slice(LANGUAGE_CLASS.length) || PLAIN_CODE,
    code: code ? textOf(code).replace(/\n$/, "") : "",
  };
}

export function sourceOf(node: SourceNode | undefined, text: string): string {
  const start = node?.position?.start.offset;
  const end = node?.position?.end.offset;
  return start === undefined || end === undefined ? "" : text.slice(start, end);
}

export function grammarOf(language: string): string | undefined {
  const name = language.toLowerCase();
  return LANGUAGE_LOADERS[name] ? name : languageFor(`.${name}`);
}

export function opensOutside(href: string | undefined): boolean {
  return href !== undefined && WEB_LINK.test(href);
}
