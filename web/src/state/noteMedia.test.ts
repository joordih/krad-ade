import { describe, expect, it } from "vitest";
import { attachmentImageFormat, noteAttachmentPath } from "./noteMedia";

describe("note attachments", () => {
  it("resolves relative attachment links from the note's folder", () => {
    expect(noteAttachmentPath("projects/ideas.md", "attachments/Pasted%20image.png")).toBe(
      "projects/attachments/Pasted image.png",
    );
    expect(noteAttachmentPath("ideas.md", "../attachments/a.png")).toBe("attachments/a.png");
    expect(noteAttachmentPath("ideas.md", "./attachments/a.png#page=2")).toBe("attachments/a.png");
  });

  it("leaves notes, anchors and external links to the note resolver", () => {
    expect(noteAttachmentPath("ideas.md", "Other.md")).toBeUndefined();
    expect(noteAttachmentPath("ideas.md", "#heading")).toBeUndefined();
    expect(noteAttachmentPath("ideas.md", "https://example.com/a.png")).toBeUndefined();
  });

  it("recognises the image formats the runtime can read", () => {
    expect(attachmentImageFormat("attachments/a.PNG")).toBe("png");
    expect(attachmentImageFormat("a.jpeg")).toBe("jpeg");
    expect(attachmentImageFormat("a.webp")).toBe("webp");
    expect(attachmentImageFormat("a.svg")).toBeUndefined();
    expect(attachmentImageFormat("a.pdf")).toBeUndefined();
  });
});
