import { describe, expect, it } from "vitest";
import { draftImages, draftKey, Drafts, EMPTY_DRAFT } from "./drafts";

const KEY = draftKey("local", { environment: "main", terminal: 7 });
const OTHER = draftKey("runner:1", { environment: "main", terminal: 7 });
const shot = { path: "/r/shot.png", format: "png" as const };
const late = { path: "/r/late.png", format: "png" as const };

function pending() {
  let settle: (accepted: boolean) => void = () => undefined;
  const reply = new Promise<boolean>((resolve) => {
    settle = resolve;
  });
  return { reply, settle };
}

function written(): Drafts {
  const drafts = new Drafts();
  drafts.change(KEY, () => ({ text: "Fix refunds", paths: ["a.ts"] }));
  return drafts;
}

describe("the draft of a chat", () => {
  it("is cleared as soon as it is sent and stays so once accepted", async () => {
    const drafts = written();
    const { reply, settle } = pending();
    const sent = drafts.send(KEY, [shot], () => reply);
    expect(drafts.of(KEY)).toMatchObject({ text: "", paths: [] });
    expect(draftImages(drafts.of(KEY), [shot])).toEqual([]);
    settle(true);
    await sent;
    expect(drafts.of(KEY)).toMatchObject({ text: "", paths: [] });
    expect(draftImages(drafts.of(KEY), [shot])).toEqual([]);
  });

  it("comes back whole when refused, even if the chat lost its images", async () => {
    const drafts = written();
    await drafts.send(KEY, [shot], async () => false);
    expect(drafts.of(KEY)).toMatchObject({ text: "Fix refunds", paths: ["a.ts"] });
    expect(draftImages(drafts.of(KEY), [shot])).toEqual([shot]);
    expect(draftImages(drafts.of(KEY), [])).toEqual([shot]);
  });

  it("keeps what was written and attached while the send was pending", async () => {
    const drafts = written();
    const { reply, settle } = pending();
    const sent = drafts.send(KEY, [shot], () => reply);
    drafts.change(KEY, ({ paths }) => ({ text: "And the tests", paths: [...paths, "b.ts"] }));
    settle(false);
    await sent;
    expect(drafts.of(KEY)).toMatchObject({ text: "Fix refunds\nAnd the tests", paths: ["a.ts", "b.ts"] });
    expect(draftImages(drafts.of(KEY), [shot, late])).toEqual([shot, late]);
  });

  it.each([
    ["in order", [0, 1]],
    ["backwards", [1, 0]],
  ])("returns separate refusals in the order they were sent when answered %s", async (_, answers) => {
    const drafts = new Drafts();
    const replies = [pending(), pending()];
    const sent = ["A", "B"].map((text, at) => {
      drafts.change(KEY, () => ({ text, paths: [`${text}.ts`], images: [{ path: `/r/${text}.png`, format: "png" }] }));
      return drafts.send(KEY, [], () => replies[at]!.reply);
    });
    drafts.change(KEY, () => ({ text: "C", paths: ["C.ts"] }));
    for (const at of answers) {
      replies[at]!.settle(false);
      await sent[at];
    }
    expect(drafts.of(KEY)).toMatchObject({ text: "A\nB\nC", paths: ["A.ts", "B.ts", "C.ts"] });
    expect(draftImages(drafts.of(KEY), []).map((image) => image.path)).toEqual(["/r/A.png", "/r/B.png"]);
  });

  it.each([
    ["typed below it", ["A\nC"], "A\nB\nC"],
    ["changed it and typed below", ["A plus", "A plus\nC"], "A plus\nB\nC"],
    ["typed above it", ["Z\nA"], "Z\nA\nB"],
    ["replaced it", ["", "C"], "B\nC"],
  ])("places the next refusal after the returned one when the user %s", async (_, edits, expected) => {
    const drafts = new Drafts();
    const replies = [pending(), pending()];
    const sent = ["A", "B"].map((text, at) => {
      drafts.change(KEY, () => ({ text }));
      return drafts.send(KEY, [], () => replies[at]!.reply);
    });
    replies[0]!.settle(false);
    await sent[0];
    for (const text of edits) drafts.change(KEY, () => ({ text }));
    replies[1]!.settle(false);
    await sent[1];
    expect(drafts.of(KEY).text).toBe(expected);
  });

  it("leaves later edits alone when the send is accepted", async () => {
    const drafts = written();
    const { reply, settle } = pending();
    const sent = drafts.send(KEY, [], () => reply);
    drafts.change(KEY, () => ({ text: "Next" }));
    settle(true);
    await sent;
    expect(drafts.of(KEY).text).toBe("Next");
  });

  it("belongs to one chat of one runtime", () => {
    expect(written().of(OTHER)).toBe(EMPTY_DRAFT);
  });
});
