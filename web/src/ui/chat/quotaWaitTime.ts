import type { SerdeSystemTime } from "../../protocol/SerdeSystemTime";

const WAIT_TEXT = "Plan limit reached. Sends";
const AT_TEXT = "at";
const RESUME_PROMPT = "continue";
const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const;
const CLOCK_PAD = 2;

function two(number: number): string {
  return String(number).padStart(CLOCK_PAD, "0");
}

export function timeOf(resumeAt: SerdeSystemTime): Date {
  return new Date(resumeAt.secs_since_epoch * 1000 + Math.floor(resumeAt.nanos_since_epoch / 1_000_000));
}

function sameDay(left: Date, right: Date): boolean {
  return left.getFullYear() === right.getFullYear() && left.getMonth() === right.getMonth() && left.getDate() === right.getDate();
}

export function resumeTimeText(resumeAt: SerdeSystemTime, now: Date): string {
  const at = timeOf(resumeAt);
  const clock = `${two(at.getHours())}:${two(at.getMinutes())}`;
  return sameDay(at, now) ? clock : `${WEEKDAYS[at.getDay()]} ${clock}`;
}

export function quotaWaitText(resumeAt: SerdeSystemTime, now: Date): string {
  return `${WAIT_TEXT} \u201c${RESUME_PROMPT}\u201d ${AT_TEXT} ${resumeTimeText(resumeAt, now)}.`;
}
