import type { ImageFormat } from "../protocol/ImageFormat";
import { isExternal } from "./noteSyntax";

const IMAGE_FORMATS: Record<string, ImageFormat> = {
  png: "png",
  jpg: "jpeg",
  jpeg: "jpeg",
  gif: "gif",
  webp: "webp",
};

function decoded(value: string): string {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

function normalized(path: string): string {
  const parts: string[] = [];
  for (const part of path.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") parts.pop();
    else parts.push(part);
  }
  return parts.join("/");
}

export function noteAttachmentPath(notePath: string, target: string): string | undefined {
  if (target === "" || target.startsWith("#") || isExternal(target)) return undefined;
  if (/\.md$/i.test(target)) return undefined;
  const at = target.indexOf("#");
  const clean = decoded(at < 0 ? target : target.slice(0, at));
  if (clean === "") return undefined;
  const folder = notePath.split("/").slice(0, -1).join("/");
  return normalized(folder === "" ? clean : `${folder}/${clean}`);
}

export function attachmentImageFormat(path: string): ImageFormat | undefined {
  const extension = path.split(".").at(-1)?.toLowerCase() ?? "";
  return IMAGE_FORMATS[extension];
}
