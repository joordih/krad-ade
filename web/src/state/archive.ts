import type { Archive } from "../protocol/Archive";
import type { ArchivedChat } from "../protocol/ArchivedChat";
import type { ArchivedSession } from "../protocol/ArchivedSession";
import type { GroupId } from "../protocol/GroupId";
import type { LooseChat } from "../protocol/LooseChat";
import type { SerdeSystemTime } from "../protocol/SerdeSystemTime";

export type ArchivedSessionEntry = {
  session: ArchivedSession;
  chats: LooseChat[];
};

export type ArchivedSessionShelf = {
  session: number;
  name: string;
  chats: LooseChat[];
};

export type ArchiveListing = {
  sessions: ArchivedSessionEntry[];
  open: ArchivedSessionShelf[];
  gone: LooseChat[];
};

export const ARCHIVE_EMPTY_TEXT = "Closed sessions and chats of this group show here.";
export const ARCHIVE_NO_MATCH_TEXT = "Nothing in the Archive matches.";
export const ARCHIVE_NO_GROUP_TEXT = "Select a group to open its Archive";
export const CLOSED_SESSIONS_LABEL = "Closed sessions";
export const CLOSED_FROM_PREFIX = "Closed from ";
export const CLOSED_CHATS_LABEL = "Closed chats";
export const ONE_CHAT_LABEL = "1 chat";
export const CHATS_LABEL = "chats";
export const CLOSED_PREFIX = "closed";
export const DETAIL_SEPARATOR = " · ";
export const ARCHIVE_DRIVE_PERMISSION = "drive";

const MILLIS_PER_SECOND = 1000;
const NANOS_PER_SECOND = 1_000_000_000;
const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const MONTH = 30 * DAY;
const YEAR = 365 * DAY;

export function nowSeconds(now = Date.now()): number {
  return Math.floor(now / MILLIS_PER_SECOND);
}

function timeValue(time: SerdeSystemTime): number {
  return time.secs_since_epoch + time.nanos_since_epoch / NANOS_PER_SECOND;
}

function newestFirst<T extends { closed: SerdeSystemTime }>(items: readonly T[]): T[] {
  return [...items].sort((left, right) => timeValue(right.closed) - timeValue(left.closed));
}

function elapsedSeconds(closed: SerdeSystemTime, now: number): number {
  return Math.max(0, Math.floor(now - timeValue(closed)));
}

export function ageLabel(seconds: number): string {
  if (seconds < MINUTE) return "just now";
  if (seconds < HOUR) return `${Math.floor(seconds / MINUTE)} min ago`;
  if (seconds < DAY) return `${Math.floor(seconds / HOUR)} h ago`;
  if (seconds < MONTH) return `${Math.floor(seconds / DAY)} d ago`;
  if (seconds < YEAR) return `${Math.floor(seconds / MONTH)} mo ago`;
  return `${Math.floor(seconds / YEAR)} y ago`;
}

export function closedLabel(closed: SerdeSystemTime, now: number): string {
  return `${CLOSED_PREFIX} ${ageLabel(elapsedSeconds(closed, now))}`;
}

export function chatsLabel(count: number): string {
  return count === 1 ? ONE_CHAT_LABEL : `${count} ${CHATS_LABEL}`;
}

function allChats(session: ArchivedSession): ArchivedChat[] {
  return [...(session.chats ?? []), ...(session.workers ?? [])];
}

export function archivedSessionChatCount(session: ArchivedSession): number {
  return (session.chats?.length ?? 0) + (session.workers?.length ?? 0);
}

export function archivedSessionDetail(session: ArchivedSession, now: number): string {
  return [chatsLabel(archivedSessionChatCount(session)), closedLabel(session.closed, now)].join(
    DETAIL_SEPARATOR,
  );
}

export function archivedChatDetail(loose: LooseChat, now: number): string {
  return closedLabel(loose.closed, now);
}

function needleOf(query: string): string {
  return query.trim().toLowerCase();
}

function archivedSessionMatches(session: ArchivedSession, needle: string): boolean {
  if (!needle) return true;
  if (session.name.toLowerCase().includes(needle)) return true;
  return allChats(session).some((chat) => chat.title.toLowerCase().includes(needle));
}

function looseChatMatches(loose: LooseChat, needle: string): boolean {
  if (!needle) return true;
  return (
    loose.chat.title.toLowerCase().includes(needle) ||
    loose.session_name.toLowerCase().includes(needle)
  );
}

function archivedHome(loose: LooseChat): number | undefined {
  if (typeof loose.home === "string") return undefined;
  return "archived" in loose.home ? loose.home.archived : undefined;
}

function openHome(loose: LooseChat): number | undefined {
  if (typeof loose.home === "string") return undefined;
  return "open" in loose.home ? loose.home.open : undefined;
}

function sessionsOf(archive: Archive | undefined, group: GroupId): ArchivedSession[] {
  const sessions = (archive?.sessions ?? []).filter((session) => session.group === group);
  return newestFirst(sessions);
}

function chatsOf(archive: Archive | undefined, group: GroupId): LooseChat[] {
  const chats = (archive?.chats ?? []).filter((chat) => chat.group === group);
  return newestFirst(chats);
}

function sessionEntries(sessions: readonly ArchivedSession[], chats: readonly LooseChat[], needle: string): ArchivedSessionEntry[] {
  return sessions.flatMap((session) => {
    const named = archivedSessionMatches(session, needle);
    const kept = chats.filter(
      (loose) => archivedHome(loose) === session.id && (named || looseChatMatches(loose, needle)),
    );
    return named || kept.length > 0 ? [{ session, chats: kept }] : [];
  });
}

function shelfFor(
  shelves: Map<number, ArchivedSessionShelf>,
  loose: LooseChat,
  session: number,
): ArchivedSessionShelf {
  const known = shelves.get(session);
  if (known) return known;
  const shelf: ArchivedSessionShelf = { session, name: loose.session_name, chats: [] };
  shelves.set(session, shelf);
  return shelf;
}

function openShelves(chats: readonly LooseChat[], needle: string): {
  open: ArchivedSessionShelf[];
  gone: LooseChat[];
} {
  const shelves = new Map<number, ArchivedSessionShelf>();
  const gone: LooseChat[] = [];
  for (const loose of chats) {
    if (!looseChatMatches(loose, needle)) continue;
    const home = openHome(loose);
    if (home !== undefined) {
      shelfFor(shelves, loose, home).chats.push(loose);
      continue;
    }
    if (loose.home === "gone") gone.push(loose);
  }
  return { open: [...shelves.values()], gone };
}

export function archiveListing(archive: Archive | undefined, group: GroupId, query: string): ArchiveListing {
  const needle = needleOf(query);
  const chats = chatsOf(archive, group);
  const sessions = sessionEntries(sessionsOf(archive, group), chats, needle);
  const loose = openShelves(chats, needle);
  return { sessions, open: loose.open, gone: loose.gone };
}

export function archiveIsEmpty(listing: ArchiveListing): boolean {
  return listing.sessions.length === 0 && listing.open.length === 0 && listing.gone.length === 0;
}

export function archiveNote(query: string): string {
  return query.trim().length === 0 ? ARCHIVE_EMPTY_TEXT : ARCHIVE_NO_MATCH_TEXT;
}

export function archiveAllows(permissions: readonly string[]): boolean {
  return permissions.includes(ARCHIVE_DRIVE_PERMISSION);
}
