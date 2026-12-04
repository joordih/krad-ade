import { describe, expect, it } from "vitest";
import { uploadLabel, uploadPercent, type UploadState } from "./uploadProgress";

const state = (overrides: Partial<UploadState>): UploadState => ({
  items: 1,
  done: 0,
  name: "notes.txt",
  sent: 0,
  total: 0,
  ...overrides,
});

describe("upload progress", () => {
  it("reports whole percentages and guards an unknown size", () => {
    expect(uploadPercent(0, 1024)).toBe(0);
    expect(uploadPercent(512, 1024)).toBe(50);
    expect(uploadPercent(1024, 1024)).toBe(100);
    expect(uploadPercent(2048, 1024)).toBe(100);
    expect(uploadPercent(10, 0)).toBe(0);
  });

  it("names the current file or the item count", () => {
    expect(uploadLabel(state({ total: 200, sent: 50, name: "notes.txt" }))).toBe("Uploading notes.txt · 25%");
    expect(uploadLabel(state({ items: 3, done: 1, total: 300, sent: 150 }))).toBe("Uploading 2 of 3 · 50%");
    expect(uploadLabel(state({ items: 3, done: 2, total: 0 }))).toBe("Uploading 3 of 3");
  });
});
