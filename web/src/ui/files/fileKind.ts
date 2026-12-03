export type FilePreview = "text" | "svg" | "image" | "binary";

const IMAGE_EXTENSIONS: ReadonlySet<string> = new Set([
  "png",
  "jpg",
  "jpeg",
  "gif",
  "webp",
  "bmp",
  "tif",
  "tiff",
  "ico",
  "pnm",
  "ppm",
  "pgm",
  "pbm",
  "svg",
]);

const BINARY_EXTENSIONS: ReadonlySet<string> = new Set([
  "pdf",
  "zip",
  "gz",
  "tgz",
  "bz2",
  "xz",
  "7z",
  "rar",
  "tar",
  "jar",
  "war",
  "ear",
  "class",
  "exe",
  "dll",
  "so",
  "dylib",
  "bin",
  "dat",
  "o",
  "a",
  "lib",
  "obj",
  "wasm",
  "pyc",
  "pyd",
  "node",
  "woff",
  "woff2",
  "ttf",
  "otf",
  "eot",
  "mp3",
  "wav",
  "ogg",
  "flac",
  "m4a",
  "mp4",
  "mov",
  "avi",
  "mkv",
  "webm",
  "sqlite",
  "db",
]);

export const BINARY_TITLE = "Binary file";
export const BINARY_NOTICE = "Binary file, not shown.";

export function extensionOf(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot < 0 ? "" : name.slice(dot + 1).toLowerCase();
}

export function filePreview(name: string): FilePreview {
  const extension = extensionOf(name);
  if (extension === "svg") return "svg";
  if (IMAGE_EXTENSIONS.has(extension)) return "image";
  if (BINARY_EXTENSIONS.has(extension)) return "binary";
  return "text";
}

export function imageLabel(name: string): string {
  const extension = extensionOf(name);
  return extension === "" ? "Image" : extension.toUpperCase();
}

export function imageNotice(name: string): string {
  return `${imageLabel(name)} images cannot be previewed in the web viewer yet. Open this file in the desktop app to see it.`;
}

export function svgDataUrl(source: string): string {
  const bytes = new TextEncoder().encode(source);
  let binary = "";
  const chunk = 0x8000;
  for (let start = 0; start < bytes.length; start += chunk) {
    binary += String.fromCharCode(...bytes.subarray(start, start + chunk));
  }
  return `data:image/svg+xml;base64,${btoa(binary)}`;
}
