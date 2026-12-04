import { describe, expect, it } from "vitest";
import type { Answer } from "../../protocol/Answer";
import type { ChatImage } from "../../protocol/ChatImage";
import type { Mention } from "../../protocol/Mention";
import { imageBytesOf, imageFormatOf, imageMime, mentionImages, mentionPaths } from "./images";

const png: ChatImage = { path: "/r/one.png", format: "png" };
const jpeg: ChatImage = { path: "/r/two.jpg", format: "jpeg" };

describe("chat images", () => {
  it("maps file names and clipboard types onto the image formats the runtime reads", () => {
    expect(imageFormatOf("shot.PNG", "")).toBe("png");
    expect(imageFormatOf("shot.jpg", "")).toBe("jpeg");
    expect(imageFormatOf("shot.jpeg", "")).toBe("jpeg");
    expect(imageFormatOf("motion.gif", "")).toBe("gif");
    expect(imageFormatOf("modern.webp", "")).toBe("webp");
    expect(imageFormatOf("clipboard", "image/png")).toBe("png");
    expect(imageFormatOf("clipboard", "IMAGE/WEBP")).toBe("webp");
    expect(imageFormatOf("notes.txt", "text/plain")).toBeUndefined();
    expect(imageFormatOf("archive.png.txt", "")).toBeUndefined();
    expect(imageFormatOf("noextension", "")).toBeUndefined();
  });

  it("gives each format its blob MIME type", () => {
    expect(imageMime("png")).toBe("image/png");
    expect(imageMime("jpeg")).toBe("image/jpeg");
    expect(imageMime("gif")).toBe("image/gif");
    expect(imageMime("webp")).toBe("image/webp");
  });

  it("reads the bytes of an image answer and ignores other answers", () => {
    const answer = { kind: "image_bytes", format: "png", bytes: [1, 2, 3] } as Answer;
    expect(imageBytesOf(answer)).toEqual({ format: "png", bytes: [1, 2, 3] });
    expect(imageBytesOf({ kind: "done" } as Answer)).toBeUndefined();
    expect(imageBytesOf({ kind: "unreadable", unreadable: { reason: "missing" } } as Answer)).toBeUndefined();
  });

  it("splits mentions into unique paths and images", () => {
    const mentions: Mention[] = [{ Path: "/r/a.ts" }, { Image: png }, { Path: "/r/a.ts" }, { Image: png }, { Image: jpeg }];
    expect(mentionPaths(mentions)).toEqual(["/r/a.ts"]);
    expect(mentionImages(mentions)).toEqual([png, jpeg]);
    expect(mentionPaths([])).toEqual([]);
    expect(mentionImages([{ Path: "/r/a.ts" }])).toEqual([]);
  });
});
