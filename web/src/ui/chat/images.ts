import type { Answer } from "../../protocol/Answer";
import type { ChatImage } from "../../protocol/ChatImage";
import type { ImageFormat } from "../../protocol/ImageFormat";
import type { Mention } from "../../protocol/Mention";
import type { PastedImage } from "../../protocol/PastedImage";

const EXTENSIONS: Record<string, ImageFormat> = { png: "png", jpg: "jpeg", jpeg: "jpeg", gif: "gif", webp: "webp" };

const MIME_TYPES: Record<string, ImageFormat> = {
  "image/png": "png",
  "image/jpeg": "jpeg",
  "image/jpg": "jpeg",
  "image/gif": "gif",
  "image/webp": "webp",
};

export const IMAGE_MIME: Record<ImageFormat, string> = {
  png: "image/png",
  jpeg: "image/jpeg",
  gif: "image/gif",
  webp: "image/webp",
};

export function imageFormatOf(name: string, type: string): ImageFormat | undefined {
  const extension = name.split(".").at(-1)?.toLowerCase() ?? "";
  return EXTENSIONS[extension] ?? MIME_TYPES[type.trim().toLowerCase()];
}

export function imageMime(format: ImageFormat): string {
  return IMAGE_MIME[format];
}

export function imageBytesOf(answer: Answer): PastedImage | undefined {
  if (answer.kind !== "image_bytes") return undefined;
  return { format: answer.format, bytes: answer.bytes };
}

export async function pastedImageOf(file: File): Promise<PastedImage | undefined> {
  const format = imageFormatOf(file.name, file.type);
  if (!format) return undefined;
  const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
  return { format, bytes };
}

export function mentionPaths(mentions: readonly Mention[]): string[] {
  const paths: string[] = [];
  for (const mention of mentions) {
    if ("Path" in mention && !paths.includes(mention.Path)) paths.push(mention.Path);
  }
  return paths;
}

export function mentionImages(mentions: readonly Mention[]): ChatImage[] {
  const images: ChatImage[] = [];
  for (const mention of mentions) {
    if ("Image" in mention && !images.some((known) => known.path === mention.Image.path)) images.push(mention.Image);
  }
  return images;
}
