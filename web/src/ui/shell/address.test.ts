import { describe, expect, it } from "vitest";
import { clearSessionAddress, hashOf, isSessionState, pairingCodeFromHash, placeFromHash, SESSION_STATE } from "./address";

describe("addresses", () => {
  it("round-trips a session place through #s=", () => {
    const place = { runtime: "runner:2", environment: "main env", session: 4 };
    expect(placeFromHash(hashOf(place))).toEqual(place);
  });

  it("ignores anything that is not a whole place", () => {
    expect(placeFromHash("")).toBeUndefined();
    expect(placeFromHash("#s=local|main")).toBeUndefined();
    expect(placeFromHash("#s=local|main|x")).toBeUndefined();
  });

  it("reads a pairing code from #pair=", () => {
    expect(pairingCodeFromHash("#pair=ABCD1234")).toBe("ABCD1234");
    expect(pairingCodeFromHash("#s=local|main|1")).toBeUndefined();
  });

  it("goes straight home after multiple selections and preserves browser back", () => {
    const stack = ["#s=local|main|1", "#s=local|main|2"];
    clearSessionAddress({
      state: SESSION_STATE,
      pushState: (_, __, url) => stack.push(String(url)),
      replaceState: () => { throw new Error("session was replaced"); },
    }, { pathname: "/", search: "?test" });
    expect(stack).toEqual(["#s=local|main|1", "#s=local|main|2", "/?test"]);
  });

  it("recognizes the history state a session selection pushes", () => {
    expect(isSessionState(SESSION_STATE)).toBe(true);
    expect(isSessionState({ krad: "session" })).toBe(true);
    expect(isSessionState(null)).toBe(false);
    expect(isSessionState({ krad: "other" })).toBe(false);
    expect(isSessionState("session")).toBe(false);
  });
});
