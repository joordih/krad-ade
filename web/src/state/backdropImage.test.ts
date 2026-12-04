import { describe, expect, it } from "vitest";
import {
  BACKDROP_IMAGE_KEY,
  BACKDROP_IMAGE_MAX_BYTES,
  backdropImageProblem,
  clearBackdropImage,
  isBackdropDataUrl,
  readBackdropImage,
  writeBackdropImage,
} from "./backdropImage";

const PNG = "data:image/png;base64,aGVsbG8=";

function storage(initial: Record<string, string> = {}) {
  const values = new Map(Object.entries(initial));
  return {
    values,
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => {
      values.set(key, value);
    },
    removeItem: (key: string) => {
      values.delete(key);
    },
  };
}

describe("backdrop image", () => {
  it("accepts image data URLs only", () => {
    expect(isBackdropDataUrl(PNG)).toBe(true);
    expect(isBackdropDataUrl("data:image/svg+xml;base64,PHN2Zz4=")).toBe(true);
    expect(isBackdropDataUrl("https://example.com/image.png")).toBe(false);
    expect(isBackdropDataUrl("data:text/plain;base64,aGVsbG8=")).toBe(false);
  });

  it("rejects non-images and files above the browser size guard", () => {
    expect(backdropImageProblem({ type: "text/plain", size: 10 })).toBe("Choose an image file.");
    expect(backdropImageProblem({ type: "image/png", size: BACKDROP_IMAGE_MAX_BYTES + 1 })).toBe(
      "Choose an image smaller than 2 MB.",
    );
    expect(backdropImageProblem({ type: "image/png", size: BACKDROP_IMAGE_MAX_BYTES })).toBeUndefined();
  });

  it("reads, writes, and clears the stored image", () => {
    const store = storage();
    expect(readBackdropImage(store)).toBeUndefined();
    expect(writeBackdropImage(PNG, store)).toBe(true);
    expect(store.values.get(BACKDROP_IMAGE_KEY)).toBe(PNG);
    expect(readBackdropImage(store)).toBe(PNG);
    clearBackdropImage(store);
    expect(readBackdropImage(store)).toBeUndefined();
  });

  it("ignores invalid data and storage failures", () => {
    expect(writeBackdropImage("https://example.com/image.png", storage())).toBe(false);
    expect(readBackdropImage(storage({ [BACKDROP_IMAGE_KEY]: "not-an-image" }))).toBeUndefined();
    expect(writeBackdropImage(PNG, { setItem: () => { throw new Error("full"); } })).toBe(false);
    expect(readBackdropImage({ getItem: () => { throw new Error("blocked"); } })).toBeUndefined();
  });
});
