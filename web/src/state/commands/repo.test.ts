import { describe, expect, it } from "vitest";
import type { FileChange } from "../../protocol/FileChange";
import {
  commitDiffCommand,
  commitFilesCommand,
  commitLogCommand,
  HISTORY_LIMIT,
  readTextCommand,
  replaceTextCommand,
  repoCommand,
  workingDiffCommand,
} from "./repo";

const change: FileChange = { path: "src/a.ts", kind: "modified", origin: null };

describe("repo commands", () => {
  it("names the environment on every request", () => {
    expect(repoCommand("main", { verb: "commit_log", repo: "/r", revisions: ["HEAD"], limit: 4 })).toEqual({
      area: "repo",
      environment: "main",
      ask: { verb: "commit_log", repo: "/r", revisions: ["HEAD"], limit: 4 },
    });
  });

  it("reads the history of HEAD and its upstream", () => {
    expect(commitLogCommand("main", "/r", ["HEAD", "origin/main"])).toEqual({
      area: "repo",
      environment: "main",
      ask: { verb: "commit_log", repo: "/r", revisions: ["HEAD", "origin/main"], limit: HISTORY_LIMIT },
    });
  });

  it("reads the files of one commit", () => {
    expect(commitFilesCommand("main", "/r", "abc123")).toEqual({
      area: "repo",
      environment: "main",
      ask: { verb: "commit_files", repo: "/r", sha: "abc123" },
    });
  });

  it("reads and replaces a file for a block revert", () => {
    expect(readTextCommand("main", "src/a.ts")).toEqual({
      area: "repo",
      environment: "main",
      ask: { verb: "read_text", path: "src/a.ts", max_bytes: 8 * 1024 * 1024 },
    });
    expect(replaceTextCommand("main", "src/a.ts", "before", "after")).toEqual({
      area: "repo",
      environment: "main",
      ask: { verb: "replace_text", path: "src/a.ts", expected: "before", text: "after" },
    });
  });

  it("asks for a working or a committed diff", () => {
    expect(workingDiffCommand("main", "/r", change)).toMatchObject({
      ask: { verb: "diff", repo: "/r", of: { kind: "working", change } },
    });
    expect(commitDiffCommand("main", "/r", "abc123", change)).toMatchObject({
      ask: { verb: "diff", repo: "/r", of: { kind: "commit", sha: "abc123", change } },
    });
  });
});
