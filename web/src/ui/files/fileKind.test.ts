import { describe, expect, it } from "vitest";
import { extensionOf, filePreview, imageLabel, imageNotice, svgDataUrl } from "./fileKind";

describe("file kinds", () => {
  it("recognises images, SVG and binary files by extension", () => {
    expect(filePreview("photo.PNG")).toBe("image");
    expect(filePreview("icon.svg")).toBe("svg");
    expect(filePreview("report.pdf")).toBe("binary");
    expect(filePreview("archive.tar.gz")).toBe("binary");
    expect(filePreview("main.rs")).toBe("text");
    expect(filePreview("Makefile")).toBe("text");
    expect(extensionOf("README.MD")).toBe("md");
    expect(extensionOf("LICENSE")).toBe("");
  });

  it("words the image notice with the format", () => {
    expect(imageLabel("photo.jpeg")).toBe("JPEG");
    expect(imageNotice("photo.png")).toContain("PNG");
    expect(imageNotice("photo.png")).toContain("desktop app");
  });

  it("builds a previewable SVG data URL", () => {
    const url = svgDataUrl('<svg xmlns="http://www.w3.org/2000/svg"><text>é</text></svg>');
    expect(url.startsWith("data:image/svg+xml;base64,")).toBe(true);
    const encoded = atob(url.slice("data:image/svg+xml;base64,".length));
    const bytes = Uint8Array.from(encoded, (character) => character.charCodeAt(0));
    expect(new TextDecoder().decode(bytes)).toContain("é");
  });
});
