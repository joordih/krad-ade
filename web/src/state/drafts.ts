import type { AgentRef } from "../protocol/AgentRef";
import type { ChatImage } from "../protocol/ChatImage";
import { chatKey, type ChatView } from "./chats";
import { followedEnd, withReturnedText } from "./returnedText";
import type { RuntimeKey } from "./runtimes";

export type DraftContent = { text: string; paths: string[]; images: ChatImage[] };

export type Returned = { order: number; end: number; paths: string[]; images: string[] };

export type Draft = DraftContent & { removed: string[]; returned: Returned[] };

export type DraftKey = string;

type Listener = () => void;

export const EMPTY_DRAFT: Draft = { text: "", paths: [], images: [], removed: [], returned: [] };

export function draftKey(runtime: RuntimeKey, chat: AgentRef): DraftKey {
  return `${runtime}/${chatKey(chat)}`;
}

function distinctImages(images: readonly ChatImage[]): ChatImage[] {
  return [...new Map(images.map((image) => [image.path, image])).values()];
}

export function draftImages(draft: Draft, attached: readonly ChatImage[]): ChatImage[] {
  return distinctImages([...attached, ...draft.images]).filter((image) => !draft.removed.includes(image.path));
}

function edited(draft: Draft, change: Partial<Draft>): Draft {
  const next = { ...draft, ...change };
  if (change.returned || next.text === draft.text) return next;
  return { ...next, returned: draft.returned.map((piece) => ({ ...piece, end: followedEnd(piece.end, draft.text, next.text) })) };
}

export function restoredDraft(draft: Draft, sent: DraftContent, order: number): Draft {
  const before = draft.returned.filter((piece) => piece.order < order);
  const after = draft.returned.filter((piece) => piece.order > order);
  const { text, end } = withReturnedText(draft.text, sent.text, before.at(-1)?.end ?? 0);
  const fromEnd = (known: number) => Math.max(end, text.length - (draft.text.length - known));
  const sentImages = sent.images.map((image) => image.path);
  const returned = [
    ...before,
    { order, end, paths: sent.paths, images: sentImages },
    ...after.map((piece) => ({ ...piece, end: fromEnd(piece.end) })),
  ];
  const paths = new Set([...sent.paths, ...draft.paths]);
  const images = new Map([...sent.images, ...draft.images].map((image) => [image.path, image]));
  const imageOrder = new Set([...returned.flatMap((piece) => piece.images), ...images.keys()]);
  return {
    text,
    paths: [...new Set([...returned.flatMap((piece) => piece.paths), ...paths])].filter((path) => paths.has(path)),
    images: [...imageOrder].flatMap((path) => images.get(path) ?? []),
    removed: draft.removed.filter((path) => !sentImages.includes(path)),
    returned,
  };
}

export class Drafts {
  private readonly known = new Map<DraftKey, Draft>();
  private readonly listeners = new Set<Listener>();
  private sends = 0;

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  of(key: DraftKey): Draft {
    return this.known.get(key) ?? EMPTY_DRAFT;
  }

  change(key: DraftKey, change: (draft: Draft) => Partial<Draft>): void {
    const draft = this.of(key);
    this.known.set(key, edited(draft, change(draft)));
    for (const listener of this.listeners) listener();
  }

  keepAttached(runtime: RuntimeKey, chats: readonly Pick<ChatView, "chat" | "attached">[]): void {
    for (const { chat, attached } of chats) {
      if (attached.length === 0) continue;
      this.change(draftKey(runtime, chat), (draft) => ({ images: draftImages(draft, attached) }));
    }
  }

  async send(key: DraftKey, attached: readonly ChatImage[], deliver: () => Promise<boolean>): Promise<void> {
    const { text, paths } = this.of(key);
    const images = draftImages(this.of(key), attached);
    this.sends += 1;
    const order = this.sends;
    this.change(key, ({ removed }) => ({
      ...EMPTY_DRAFT,
      removed: [...new Set([...removed, ...images.map((image) => image.path)])],
    }));
    if (!(await deliver())) this.change(key, (draft) => restoredDraft(draft, { text, paths, images }, order));
  }
}

export const drafts = new Drafts();
