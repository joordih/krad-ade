import { describe, expect, it } from "vitest";
import { MAX_READ_BYTES, readFileCommand } from "./files";

describe("file commands", () => {
  it("reads from the start, capped by the runtime's byte limit and truncating", () => {
    expect(readFileCommand("main", "/r/src/main.rs")).toEqual({
      area: "file",
      environment: "main",
      ask: {
        verb: "read",
        path: "/r/src/main.rs",
        from: 0,
        limit: MAX_READ_BYTES,
        over: "truncate",
      },
    });
  });
});
