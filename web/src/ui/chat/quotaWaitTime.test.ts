import { describe, expect, it } from "vitest";
import type { SerdeSystemTime } from "../../protocol/SerdeSystemTime";
import { quotaWaitText, resumeTimeText, timeOf } from "./quotaWaitTime";

const NOW = new Date(2026, 0, 5, 9, 0);

function at(date: Date): SerdeSystemTime {
  return { secs_since_epoch: Math.floor(date.getTime() / 1000), nanos_since_epoch: 0 };
}

describe("a chat waiting for its plan limit", () => {
  it("names the message it will send and the local time it sends it", () => {
    expect(quotaWaitText(at(new Date(2026, 0, 5, 14, 32)), NOW)).toBe("Plan limit reached. Sends \u201ccontinue\u201d at 14:32.");
  });

  it("pads the clock and names the weekday when the limit resets another day", () => {
    expect(resumeTimeText(at(new Date(2026, 0, 5, 8, 5)), NOW)).toBe("08:05");
    expect(resumeTimeText(at(new Date(2026, 0, 6, 0, 5)), NOW)).toBe("Tue 00:05");
  });

  it("reads the seconds and nanoseconds of the runtime's system time", () => {
    expect(timeOf({ secs_since_epoch: 1_767_610_000, nanos_since_epoch: 500_000_000 }).getTime()).toBe(1_767_610_000_500);
  });
});
