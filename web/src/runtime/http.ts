import type { PairingPermissions } from "../protocol/PairingPermissions";
import { hexOf } from "../state/ids";

export const PAIRING_PATH = "/pairing";
export const UPLOAD_PATH = "/upload";
export const THEME_PATH = "/theme.css";
const INSTALL_KEY = "krad-web-install";
const INSTALL_PREFIX = "web-";
const INSTALL_BYTES = 12;

export class HttpError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

const JSON_HEADERS = { "Content-Type": "application/json" };

async function failed(response: Response): Promise<HttpError> {
  const body = (await response.json().catch(() => ({}))) as { error?: string };
  return new HttpError(response.status, body.error ?? response.statusText);
}

export function installId(storage: Pick<Storage, "getItem" | "setItem"> = localStorage): string {
  const known = storage.getItem(INSTALL_KEY);
  if (known) return known;
  const random = crypto.getRandomValues(new Uint8Array(INSTALL_BYTES));
  const made = INSTALL_PREFIX + hexOf(random);
  storage.setItem(INSTALL_KEY, made);
  return made;
}

export async function redeemPairingCode(code: string, device: string): Promise<PairingPermissions> {
  const response = await fetch(PAIRING_PATH, {
    method: "POST",
    headers: JSON_HEADERS,
    body: JSON.stringify({ code: code.trim().toUpperCase(), install: installId(), device }),
    credentials: "same-origin",
  });
  if (!response.ok) throw await failed(response);
  return (await response.json()) as PairingPermissions;
}

export async function forgetPairing(): Promise<void> {
  const response = await fetch(PAIRING_PATH, { method: "DELETE", credentials: "same-origin" });
  if (!response.ok) throw await failed(response);
}

const OK_STATUS_MIN = 200;
const OK_STATUS_MAX = 300;

function parsedBody(text: string): unknown {
  try {
    return JSON.parse(text) as unknown;
  } catch {
    return undefined;
  }
}

function errorText(body: unknown): string | undefined {
  if (typeof body !== "object" || body === null) return undefined;
  const error = (body as { error?: unknown }).error;
  return typeof error === "string" ? error : undefined;
}

export function upload(
  environment: string,
  dir: string,
  file: File,
  onProgress?: (sent: number, total: number) => void,
): Promise<string> {
  const query = new URLSearchParams({ environment, dir, name: file.name });
  return new Promise((resolve, reject) => {
    const request = new XMLHttpRequest();
    request.open("POST", `${UPLOAD_PATH}?${query.toString()}`);
    request.withCredentials = true;
    request.responseType = "text";
    request.upload.onprogress = (event) => {
      if (event.lengthComputable) onProgress?.(event.loaded, event.total);
    };
    request.onload = () => {
      const body = parsedBody(request.responseText);
      if (request.status >= OK_STATUS_MIN && request.status < OK_STATUS_MAX) {
        const path = (body as { path?: unknown } | undefined)?.path;
        if (typeof path === "string") {
          resolve(path);
          return;
        }
        reject(new HttpError(request.status, "The upload response did not include a path."));
        return;
      }
      reject(new HttpError(request.status, errorText(body) ?? request.statusText));
    };
    request.onerror = () => reject(new HttpError(0, "The upload could not be sent."));
    request.onabort = () => reject(new HttpError(0, "The upload was cancelled."));
    request.ontimeout = () => reject(new HttpError(0, "The upload timed out."));
    request.send(file);
  });
}

export function reloadTheme(document: Document = window.document): void {
  const link = document.querySelector<HTMLLinkElement>(`link[href^="${THEME_PATH}"]`);
  if (!link) return;
  const reloaded = () => {
    for (const listener of themeReloads) listener();
  };
  link.addEventListener("load", reloaded, { once: true });
  link.href = `${THEME_PATH}?at=${Date.now()}`;
}

const themeReloads = new Set<() => void>();

export function onThemeReload(listener: () => void): () => void {
  themeReloads.add(listener);
  return () => themeReloads.delete(listener);
}
