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
    ["C:\\Users\\Ada\\OneDrive - Contoso\\R & D\\main.rs", "C:\\Users\\Ada\\OneDrive - Contoso\\R & D\\main.rs"],
    ["C:\\Error Logs\\Visual Studio 2022\\v1.2 beta\\main.rs", "C:\\Error Logs\\Visual Studio 2022\\v1.2 beta\\main.rs"],
    ["C:/work/Node.js Projects/src/main.rs", "C:\\work\\Node.js Projects\\src\\main.rs"],
    ["C:/work/project [old]/main.rs", "C:\\work\\project [old]\\main.rs"],
    ["C:/Users/Ada/OneDrive - contoso/src/main.rs", "C:\\Users\\Ada\\OneDrive - contoso\\src\\main.rs"],
    ["C:/work/[wip] app/node.js demo/main.rs", "C:\\work\\[wip] app\\node.js demo\\main.rs"],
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

  it.each([
    ["C:\\repo [INFO] see /tmp/main.rs:12", "/tmp/main.rs"],
    ["C:\\repo /tmp/main.rs:12", "/tmp/main.rs"],
    ["\\\\?\\C:\\repo [INFO] see /tmp/main.rs:12", "/tmp/main.rs"],
    ["C:\\repo> src\\main.rs:12", "src\\main.rs"],
    ["C:\\repo: src\\main.rs:12", "src\\main.rs"],
    ["C:\\repo && cd app -> src\\main.rs:12", "src\\main.rs"],
    ["\\\\server - error at src\\main.rs:12", "src\\main.rs"],
    ["\"C:/Users/Doe, john\" src/main.rs:12", "src/main.rs"],
  ])("leaves the text before the link of %s out of it", (text, path) => {
    expect(fileLinksIn(text)).toEqual([
      {
        text: `${path}:12`,
        path,
        line: 12,
        column: undefined,
        start: text.indexOf(path),
        end: text.indexOf(path) + path.length + 2,
      },
    ]);
  });

  it.each([
    "C:/Users/Doe, john/src/main.rs",
    "C:/Users/Doe  John/src/main.rs",
    "C:/work/a && b/src/main.rs",
    "C:/repo found issue in src/main.rs",
    "\\\\server\\share\\Doe, john\\main.rs",
    "\\\\?\\C:\\Users\\Doe; john\\main.rs",
  ])("opens %s whole when it is quoted", (path) => {
    for (const quote of ['"', "'", "`"]) {
      for (const [written, column] of [
        [`${path}:12`, undefined],
        [`${path}:12:4`, 4],
        [`${path}${quote}:12`, undefined],
        [`${path}${quote}:12:4`, 4],
      ] as const) {
        const closing = written.includes(quote) ? "" : quote;
        expect(fileLinksIn(`at ${quote}${written}${closing}, see lib/a.rs:3`)).toEqual([
          { text: written, path, line: 12, column, start: 4, end: 3 + written.length },
          expect.objectContaining({ path: "lib/a.rs", line: 3 }),
        ]);
      }
    }
  });

  it.each([
    "C:/Users/Doe, Ada/src/main.rs:2",
    "C:/Users/Doe, john/src/main.rs:12",
    "C:/Users/Doe; john/src/main.rs:12",
    "C:/Users/Doe  john/src/main.rs:12",
    "C:/Users/Doe   John/src/main.rs:12",
    "C:/work/a && b/src/main.rs:12",
    "C:/work/my error in prod/src/main.rs:12",
    "C:/work/x [INFO] y/src/main.rs:12",
    "C:/work/x (y/src/main.rs:12",
    "\"C:/Users/Doe, john/src/main.rs:12: unused",
    "C:\\repo - error at src\\main.rs:12",
    "C:\\repo - Error at src\\main.rs:12",
    "C:\\repo, src\\main.rs:12",
    "C:\\repo  src\\main.rs:12",
    "C:\\repo (src\\main.rs:12)",
    "C:\\repo [INFO] src\\main.rs:12",
    "C:/repo found issue in src/main.rs:12",
    "C:/repo test failed with 2 errors in src/main.rs:12",
    "C:/repo mismatch on src/main.rs:12",
    "C:/work/Node.js Projects - error at src/main.rs:12",
    "\\\\wsl.localhost\\Ubuntu\\repo, src\\main.rs:12",
    "C:/work/Notes in progress/src/main.rs:2",
    "C:/work/copy from old/src/main.rs:2",
    "C:/work/project [old] copy/src/main.rs:2",
    "C:\\repo\\out.log from src\\main.rs:12",
    "C:\\repo\\a.js imports src\\main.rs:12",
    "C:/repo see src/main.rs:12",
    "\\\\server\\share\\Doe, Ada\\main.rs:2",
    "\\\\?\\C:\\Users\\Doe, Ada\\main.rs:2",
  ])("offers no part of %s when it cannot tell where the path ends", (text) => {
    expect(fileLinksIn(text)).toEqual([]);
    expect(fileLinksIn(`${text} then lib/a.rs:3`).map((link) => link.path)).toEqual(["lib/a.rs"]);
  });

  it.each([
    ["error:C:/Users/Ada Doe/src/main.rs:2", "C:/Users/Ada Doe/src/main.rs"],
    ["at file:///C:/Users/Ada Doe/src/main.rs:2", "C:/Users/Ada Doe/src/main.rs"],
    ["--> C:/Users/Ada Doe/src/main.rs:2", "C:/Users/Ada Doe/src/main.rs"],
    ["path=\\\\server\\share\\Ada Doe\\main.rs:2", "\\\\server\\share\\Ada Doe\\main.rs"],
  ])("opens the whole path of %s", (text, path) => {
    expect(fileLinksIn(text).map((link) => link.path)).toEqual([path]);
  });

  it("reads a dash inside a name as part of it", () => {
    expect(fileLinksIn("C:\\repo - src\\main.rs:12").map((link) => link.path)).toEqual(["C:\\repo - src\\main.rs"]);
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
    expect(paths("/home/ada, see /tmp/main.rs:2")).toEqual(["/tmp/main.rs"]);
    expect(paths("/mnt/c:/main.rs:2")).toEqual([]);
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
