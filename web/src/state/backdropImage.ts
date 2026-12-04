export const BACKDROP_IMAGE_KEY = "krad-web:backdrop-image";
export const BACKDROP_IMAGE_MAX_BYTES = 2 * 1024 * 1024;

export function isBackdropDataUrl(value: string): boolean {
  return /^data:image\/[a-z0-9.+-]+;base64,/i.test(value);
}

export function backdropImageProblem(file: Pick<File, "type" | "size">): string | undefined {
  if (!file.type.startsWith("image/")) return "Choose an image file.";
  if (file.size > BACKDROP_IMAGE_MAX_BYTES) return "Choose an image smaller than 2 MB.";
  return undefined;
}

export function readBackdropImage(storage: Pick<Storage, "getItem"> = localStorage): string | undefined {
  try {
    const stored = storage.getItem(BACKDROP_IMAGE_KEY);
    return stored && isBackdropDataUrl(stored) ? stored : undefined;
  } catch {
    return undefined;
  }
}

export function writeBackdropImage(dataUrl: string, storage: Pick<Storage, "setItem"> = localStorage): boolean {
  if (!isBackdropDataUrl(dataUrl)) return false;
  try {
    storage.setItem(BACKDROP_IMAGE_KEY, dataUrl);
    return true;
  } catch {
    return false;
  }
}

export function clearBackdropImage(storage: Pick<Storage, "removeItem"> = localStorage): void {
  try {
    storage.removeItem(BACKDROP_IMAGE_KEY);
  } catch {
    return;
  }
}

export function readFileDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === "string") resolve(reader.result);
      else reject(new Error("The image could not be read."));
    };
    reader.onerror = () => reject(new Error("The image could not be read."));
    reader.readAsDataURL(file);
  });
}
