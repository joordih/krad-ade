import type { Session } from "../../protocol/Session";

const CLOUD_LABEL = "Cloud";
const TITLE_SEPARATOR = " · ";

export function badgeInitial(name: string): string {
  return ([...name.trim()][0] ?? "").toUpperCase();
}

export function sessionTitle(session: Pick<Session, "name" | "cloud">): string {
  return session.cloud ? [session.name, CLOUD_LABEL, session.cloud.branch].join(TITLE_SEPARATOR) : session.name;
}
