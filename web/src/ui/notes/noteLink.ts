import { defaultUrlTransform } from "react-markdown";

export const WIKI_PREFIX = "krad-note:";

export function noteUrlTransform(url: string): string {
  if (url.startsWith(WIKI_PREFIX)) return url;
  return defaultUrlTransform(url);
}
