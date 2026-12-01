import { describe, expect, it } from "vitest";
import type { HistoryCommit } from "../protocol/HistoryCommit";
import { commitAge, commitTooltip, labelName, labelTone, visibleLabels } from "./history";

const time = (seconds: number) => ({ secs_since_epoch: seconds, nanos_since_epoch: 0 });

function commit(labels: HistoryCommit["labels"] = []): HistoryCommit {
  return { sha: "0123456789abcdef", parents: [], author: "Raul", time: time(1000), labels, subject: "Fix the thing" };
}

describe("commit history", () => {
  it("describes how old a commit is", () => {
    expect(commitAge(time(1000), 1000)).toBe("just now");
    expect(commitAge(time(1000), 1120)).toBe("2 min ago");
    expect(commitAge(time(1000), 1000 + 7200)).toBe("2 h ago");
    expect(commitAge(time(1000), 1000 + 3 * 86400)).toBe("3 d ago");
    expect(commitAge(time(1000), 1000 + 90 * 86400)).toBe("3 mo ago");
    expect(commitAge(time(1000), 1000 + 800 * 86400)).toBe("2 y ago");
  });

  it("names and colours branch, remote and tag labels", () => {
    const branch = { branch: { name: "main", current: true } };
    const remote = { remote: "origin/main" };
    const tag = { tag: "v1" };
    expect(labelName(branch)).toBe("main");
    expect(labelName(remote)).toBe("origin/main");
    expect(labelName(tag)).toBe("v1");
    expect(labelTone(branch)).toBe("accent");
    expect(labelTone(remote)).toBe("info");
    expect(labelTone(tag)).toBe("warning");
  });

  it("shows at most two labels", () => {
    const labels = [
      { branch: { name: "main", current: true } },
      { tag: "v1" },
      { remote: "origin/main" },
    ];
    expect(visibleLabels(labels)).toEqual(labels);
  });

  it("builds the hover tooltip of a commit row", () => {
    expect(commitTooltip(commit([{ branch: { name: "main", current: true } }]), 1000)).toBe(
      "01234567 · Raul · just now · main\nFix the thing",
    );
    expect(commitTooltip(commit(), 1000)).toBe("01234567 · Raul · just now\nFix the thing");
  });
});
