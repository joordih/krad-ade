import { describe, expect, it } from "vitest";
import { normalizePath } from "../../state/paths";
import {
  externalUrl,
  fileLinksIn,
  linkAt,
  resolveFileLink,
  webLinksIn,
} from "./terminalLinks";

describe("terminal links", () => {
  it("finds file and line links in terminal text", () => {
    expect(fileLinksIn("error at src/main.ts:12:4 while reading")).toEqual([
      {
        text: "src/main.ts:12:4",
        path: "src/main.ts",
        line: 12,
        column: 4,
        start: 9,
        end: 24,
      },
    ]);
    expect(fileLinksIn("see /home/me/app/main.rs:9")).toEqual([
      {
        text: "/home/me/app/main.rs:9",
        path: "/home/me/app/main.rs",
        line: 9,
        column: undefined,
        start: 4,
        end: 25,
      },
    ]);
    expect(fileLinksIn("two: ../a/b.rb:2 and ./c.py:3")).toHaveLength(2);
    expect(fileLinksIn("not a link: src/main.ts")).toEqual([]);
    expect(fileLinksIn("https://example.com/main.ts:4")).toEqual([]);
  });

  it("finds and resolves Windows file links", () => {
    expect(fileLinksIn("see C:\\work\\app\\main.rs:9:2")).toEqual([
      { text: "C:\\work\\app\\main.rs:9:2", path: "C:\\work\\app\\main.rs", line: 9, column: 2, start: 4, end: 26 },
    ]);
    expect(fileLinksIn("at src\\main.ts:3")[0]?.path).toBe("src\\main.ts");
    expect(resolveFileLink("C:\\work", "src/main.ts")).toBe("C:\\work\\src\\main.ts");
    expect(resolveFileLink("C:\\work", "..\\main.ts")).toBe("C:\\main.ts");
    expect(resolveFileLink("C:\\work", "D:/other/main.ts")).toBe("D:\\other\\main.ts");
  });

  it.each([
    ["\\\\wsl.localhost\\Ubuntu\\home\\a\\main.rs", "\\\\wsl.localhost\\Ubuntu\\home\\a\\main.rs"],
    ["\\\\wsl$\\Ubuntu\\home\\Ada Doe\\main.rs", "\\\\wsl$\\Ubuntu\\home\\Ada Doe\\main.rs"],
    ["C:\\Users\\Ada Doe\\work\\main.rs", "C:\\Users\\Ada Doe\\work\\main.rs"],
    ["C:/Users/Ada Doe/work/main.rs", "C:\\Users\\Ada Doe\\work\\main.rs"],
    ["C:\\Users\\Ada Doe\\work/src/my file.rs", "C:\\Users\\Ada Doe\\work\\src\\my file.rs"],
    ["C:\\Program Files (x86)\\José\\main.rs", "C:\\Program Files (x86)\\José\\main.rs"],
    ["C:\\\\work\\\\main.rs", "C:\\work\\main.rs"],
    ["\\\\?\\C:\\work\\main.rs", "C:\\work\\main.rs"],
    ["\\\\?\\C:\\Users\\Ada Doe\\main.rs", "C:\\Users\\Ada Doe\\main.rs"],
    ["\\\\?\\UNC\\wsl.localhost\\Ubuntu\\home\\a\\main.rs", "\\\\wsl.localhost\\Ubuntu\\home\\a\\main.rs"],
  ])("opens %s whole and never a part of it", (written, opened) => {
    for (const before of ["", "error at ", "("]) {
      const links = fileLinksIn(`${before}${written}:2:7: unused`);
      expect(links).toEqual([
        {
          text: `${written}:2:7`,
          path: written,
          line: 2,
          column: 7,
          start: before.length,
          end: before.length + written.length + 3,
        },
      ]);
      expect(resolveFileLink("C:\\other", links[0]!.path)).toBe(opened);
    }
  });

  it("tells several Windows links of a line apart", () => {
    const paths = (text: string) => fileLinksIn(text).map((link) => link.path);
    expect(paths("C:\\a b\\x.rs:1 and \\\\s\\d e\\y.rs:2, src\\z.rs:3")).toEqual([
      "C:\\a b\\x.rs",
      "\\\\s\\d e\\y.rs",
      "src\\z.rs",
    ]);
    expect(paths("PS C:\\my work> src\\main.rs:2")).toEqual(["src\\main.rs"]);
    expect(paths("C:\\Users\\Ada Doe\\work\\main.rs")).toEqual([]);
  });

  it("keeps reading POSIX links as before", () => {
    const paths = (text: string) => fileLinksIn(text).map((link) => link.path);
    expect(paths("cp /a/b.rs:1 ./c.rs:2 ~ d/e.rs:3")).toEqual(["/a/b.rs", "./c.rs", "d/e.rs"]);
    expect(paths("at (/srv/app/main.ts:4:2)")).toEqual(["/srv/app/main.ts"]);
    expect(resolveFileLink("/r", "/srv/a\\b.ts")).toBe("/srv/a\\b.ts");
  });

  it("finds web links and drops trailing punctuation", () => {
    expect(webLinksIn("open https://example.com/path?q=1, then")).toEqual([
      { text: "https://example.com/path?q=1", start: 5, end: 32 },
    ]);
    expect(webLinksIn("see http://example.com.")).toEqual([{ text: "http://example.com", start: 4, end: 21 }]);
    expect(webLinksIn("ftp://example.com")).toEqual([]);
  });

  it("normalizes relative paths against the group root", () => {
    expect(normalizePath("/r/src/../main.ts")).toBe("/r/main.ts");
    expect(normalizePath("src/./main.ts")).toBe("src/main.ts");
    expect(normalizePath("../main.ts")).toBe("../main.ts");
    expect(normalizePath("/")).toBe("/");
    expect(resolveFileLink("/r", "src/main.ts")).toBe("/r/src/main.ts");
    expect(resolveFileLink("/r", "../main.ts")).toBe("/main.ts");
    expect(resolveFileLink("/r", "/tmp/main.ts")).toBe("/tmp/main.ts");
    expect(resolveFileLink(null, "src/main.ts")).toBe("src/main.ts");
  });

  it("maps a column to a link and rejects unsafe urls", () => {
    const links = fileLinksIn("src/main.ts:12");
    expect(linkAt(links, 2)?.path).toBe("src/main.ts");
    expect(linkAt(links, 30)).toBeUndefined();
    expect(externalUrl("https://example.com")).toBe("https://example.com");
    expect(externalUrl("javascript:alert(1)")).toBeUndefined();
  });
});
