import { describe, expect, it } from "vitest";
import type { CloudNews } from "../protocol/CloudNews";
import type { RunnerNotice } from "../protocol/RunnerNotice";
import type { RunnerState } from "../protocol/RunnerState";
import type { Settings } from "../protocol/Settings";
import type { Snapshot } from "../protocol/Snapshot";
import {
  ADD_RUNNER_DETAIL,
  BRING_TO_LOCAL,
  OPEN_PULL_REQUEST,
  PUSH_BRANCH,
  SEND_TO_CLOUD,
  cloudAnswered,
  cloudOffered,
  cloudSessionActions,
  cloudSessions,
  groupCloud,
  hostedCloudItem,
  type LocalSession,
  type LocalView,
} from "./cloud";
import { cloudNewsNotice, runnerNewsNotice, runnerRemovedNotice } from "./cloudNews";
import {
  TOKEN_EMPTY,
  TOKEN_MALFORMED,
  claudeTokenError,
  cliLabel,
  lingerWarning,
  loginsSummary,
  runnerLabel,
  runnerLogin,
  runnerNameError,
  runnerReach,
  sshDestinationError,
  withRunnerAdded,
  withRunnerLogins,
  withRunnerOfflineWebhooks,
  withRunnerRemoved,
  withRunnerShown,
  withoutRunnerShown,
} from "./cloudRunners";
import { LOCAL, runnerKey } from "./runtimes";

const LINGER = "The host does not keep user services running after you log out, so sessions stop with your last SSH login. Ask its administrator to run `loginctl enable-linger` for your user.";

const settings = {
  cloud: {
    max_sessions: 4,
    runners: [
      { id: 3, name: "Build box", destination: "me@build" },
      { id: 8, name: "", destination: "me@other" },
    ],
  },
} as unknown as Settings;

const group = { id: 2, name: "App", root: "/repo" };

function view(git: unknown[]): LocalView {
  return {
    environments: [
      {
        name: "main",
        host: { kind: "local" },
        nodes: [],
        meta: {},
        next_id: 1,
        title: null,
        groups: [group],
        sessions: [],
      },
    ],
    snapshot: {
      settings,
      git,
      environments: [],
      hosts: { hosts: [], prompts: [], local: [], adapters: [] },
      runners: { shown: [], buses: [], logins: [] },
      hosted: [],
    } as unknown as Snapshot,
  };
}

const remoteGit = [{ host: { kind: "local" }, root: "/repo", git: { refs: { branches: [{ name: "main", place: { place: "remote", remote: "origin" }, upstream: null, is_head: false }], tags: [] } } }];
const localGit = [{ host: { kind: "local" }, root: "/repo", git: { refs: { branches: [{ name: "main", place: { place: "local" }, upstream: null, is_head: true }], tags: [] } } }];

const item = (cloud: boolean, groupId: number | null = 2): LocalSession => ({
  runtime: LOCAL,
  environment: "main",
  session: { id: 4, group: groupId, cloud: cloud ? { runner: 3 } : null },
  cloud,
});

describe("cloud drafts", () => {
  it("keeps each offered patch once and forgets an answered one", () => {
    const first = cloudOffered({ drafts: [], opened: undefined }, 7);
    const again = cloudOffered(first, 7);
    expect(again.drafts).toEqual([7]);
    expect(cloudAnswered(again, 7).drafts).toEqual([]);
  });
});

describe("runner state", () => {
  it("labels every state the way the desktop does", () => {
    expect(runnerLabel(undefined)).toBe("In a state this version does not know");
    expect(runnerLabel({ state: "not_connected" })).toBe("Not connected");
    expect(runnerLabel({ state: "connecting" })).toBe("Connecting");
    expect(runnerLabel({ state: "signing_in" })).toBe("Signing in…: answer ssh in the sign-in dialog");
    expect(runnerLabel({ state: "installing" })).toBe("Installing the runner");
    expect(runnerLabel({ state: "ready", linger: "enabled" })).toBe("Ready");
    expect(runnerLabel({ state: "update_pending", linger: "enabled" })).toBe("Ready; the update starts once no session runs");
    expect(runnerLabel({ state: "failed", reason: "no ssh" })).toBe("Failed: no ssh");
  });

  it("warns only when the host does not keep user services", () => {
    expect(lingerWarning({ state: "ready", linger: "enabled" })).toBeUndefined();
    expect(lingerWarning({ state: "connecting" })).toBeUndefined();
    expect(lingerWarning({ state: "ready", linger: "unavailable" })).toBe(LINGER);
    expect(lingerWarning({ state: "update_pending", linger: "unavailable" })).toBe(LINGER);
  });

  it("describes the reached runtime and its hosted sessions", () => {
    expect(runnerReach(undefined)).toBe("Reaching its runtime");
    const snapshot = { hosted: [{}, {}] } as unknown as Snapshot;
    expect(runnerReach({ snapshot, build: "1.2.3" })).toBe("Runtime 1.2.3, 2 sessions");
    expect(runnerReach({ snapshot: { hosted: [{}] } as unknown as Snapshot, build: "1.2.3" })).toBe("Runtime 1.2.3, 1 session");
  });
});

describe("runner snapshots", () => {
  it("replaces a shown runner and removes its three records", () => {
    const base = {
      shown: [{ runner: 3, state: { state: "connecting" } as RunnerState }],
      buses: [{ runner: 3, bus: { bus: "absent" as const } }],
      logins: [{ runner: 3, logins: [], claude_token: false }],
    };
    const changed = withRunnerShown(base, { runner: 3, state: { state: "ready", linger: "enabled" } });
    expect(changed.shown).toEqual([{ runner: 3, state: { state: "ready", linger: "enabled" } }]);
    expect(withoutRunnerShown(base, 3)).toEqual({ shown: [], buses: [], logins: [] });
    const logins = { runner: 3, logins: [{ cli: "claude" as const, login: "signed_in" as const }], claude_token: true };
    expect(withRunnerLogins(base, logins).logins).toEqual([logins]);
  });

  it("switches offline webhooks on one runner only", () => {
    const next = withRunnerOfflineWebhooks(settings, 3, true);
    expect(next.cloud?.runners?.map((runner) => runner.offline_webhooks)).toEqual(["send", undefined]);
    expect(withRunnerOfflineWebhooks(next, 3, false).cloud?.runners?.[0]?.offline_webhooks).toBe("off");
  });
});

describe("runner sign-ins", () => {
  it("groups logins in desktop order with the desktop labels", () => {
    expect(
      loginsSummary([
        { cli: "codex", login: "missing" },
        { cli: "claude", login: "signed_out" },
        { cli: "github", login: "signed_out" },
        { cli: "opencode", login: "signed_in" },
      ]),
    ).toBe("Needs sign-in: Claude Code, GitHub CLI · Signed in: opencode · Not installed: Codex");
    expect(loginsSummary([])).toBeUndefined();
  });

  it("treats a kept Claude token as signed in", () => {
    const logins = { runner: 3, logins: [{ cli: "claude" as const, login: "signed_out" as const }], claude_token: true };
    expect(runnerLogin(logins, "claude")).toBe("signed_in");
    expect(runnerLogin(logins, "codex")).toBeUndefined();
    expect(cliLabel("github")).toBe("GitHub CLI");
    expect(cliLabel("opencode")).toBe("opencode");
  });
});

describe("Claude token", () => {
  it("accepts one printable word and explains what it wants", () => {
    expect(claudeTokenError("  ")).toBe(TOKEN_EMPTY);
    expect(claudeTokenError("two words")).toBe(TOKEN_MALFORMED);
    expect(claudeTokenError("line\nbreak")).toBe(TOKEN_MALFORMED);
    expect(claudeTokenError("sk-ant-abc_123")).toBeUndefined();
  });
});

describe("runner form", () => {
  it("checks names and SSH destinations before saving", () => {
    expect(runnerNameError(" ")).toBe("Enter a name for the cloud runner");
    expect(runnerNameError("x".repeat(65))).toBe("Keep the name to 64 characters");
    expect(runnerNameError("Build box")).toBeUndefined();
    expect(sshDestinationError("")).toBe("Enter the SSH destination");
    expect(sshDestinationError("-oProxy")).toBe("The SSH destination cannot start with '-'");
    expect(sshDestinationError("a b")).toBe("The SSH destination cannot contain spaces");
    expect(sshDestinationError("@host")).toBe("The SSH destination has no host");
    expect(sshDestinationError("host:0")).toBe("The SSH port is a number from 1 to 65535");
    expect(sshDestinationError("user@host:2222")).toBeUndefined();
    expect(sshDestinationError("[::1]:22")).toBeUndefined();
  });

  it("adds a runner with the next id and removes it from the settings", () => {
    const added = withRunnerAdded(settings, "  New box ", " me@new ");
    const runner = added.cloud?.runners?.at(-1);
    expect(runner).toMatchObject({ id: 9, name: "New box", destination: "me@new" });
    expect(added.cloud?.last_id).toBe(9);
    expect(withRunnerRemoved(added, 3).cloud?.runners?.map((known) => known.id)).toEqual([8, 9]);
  });
});

describe("cloud actions", () => {
  it("sends a local group session to every configured runner", () => {
    expect(cloudSessionActions(view(remoteGit), item(false), true)).toEqual([
      { kind: "send", runner: 3, label: SEND_TO_CLOUD, detail: "Build box" },
      { kind: "send", runner: 8, label: SEND_TO_CLOUD, detail: "8" },
    ]);
    expect(cloudSessionActions(view(remoteGit), item(false), false)).toEqual([]);
  });

  it("blocks sending without runners, a remote or a known repository", () => {
    const noRunners = view(remoteGit);
    noRunners.snapshot = { ...noRunners.snapshot!, settings: { cloud: { max_sessions: 2 } } as Settings };
    expect(cloudSessionActions(noRunners, item(false), true)).toEqual([{ kind: "blocked", label: SEND_TO_CLOUD, detail: ADD_RUNNER_DETAIL }]);
    expect(cloudSessionActions(view(localGit), item(false), true)).toEqual([{ kind: "blocked", label: SEND_TO_CLOUD, detail: "The group has no git remote" }]);
    expect(cloudSessionActions(view([]), item(false), true)).toEqual([{ kind: "blocked", label: SEND_TO_CLOUD, detail: "The group's repository is not known yet" }]);
    expect(cloudSessionActions(view(remoteGit), item(false, null), true)).toEqual([]);
  });

  it("offers push, request and bring home only while the runner is configured", () => {
    expect(cloudSessionActions(view(remoteGit), item(true), true)).toEqual([
      { kind: "push", label: PUSH_BRANCH },
      { kind: "open_request", label: OPEN_PULL_REQUEST },
      { kind: "bring_home", label: BRING_TO_LOCAL },
    ]);
    const removed = item(true);
    removed.session.cloud = { runner: 99 };
    expect(cloudSessionActions(view(remoteGit), removed, true)).toEqual([]);
  });

  it("lists runners for a new cloud session in a group", () => {
    expect(groupCloud(view(remoteGit), "main", group)).toEqual({
      blocked: undefined,
      choices: [
        { runner: 3, label: "Build box", detail: "In a state this version does not know" },
        { runner: 8, label: "8", detail: "In a state this version does not know" },
      ],
    });
    expect(groupCloud(view(remoteGit), "main", { ...group, root: "/other" })).toEqual({
      blocked: "The group's repository is not known yet",
      choices: [],
    });
  });
});

describe("hosted sessions", () => {
  const hosted = {
    environment: "cloud-main",
    session: 9,
    name: "Cloud app",
    look: {},
    origin: { environment: "main", group: 2 },
    branch: "krad/app",
    chats: [{ target: { state: "WaitingForInput" }, model: "opus", effort: null, asks: 1, spend: { tokens: 0, cost: 0 }, last_activity: null, seq: null }],
    spend: { tokens: 0, cost: 0 },
    last_activity: null,
    seq: null,
  };

  it("finds each hosted session under the runner that runs it", () => {
    const localSession = { id: 4, group: 2, cloud: { runner: 3 } };
    const views = {
      [LOCAL]: {
        snapshot: { environments: [{ name: "main", sessions: [localSession] }] } as unknown as Snapshot,
      },
      [runnerKey(3)]: { snapshot: { hosted: [hosted] } as unknown as Snapshot },
    };
    const found = cloudSessions(views);
    expect(found).toHaveLength(1);
    expect(found[0]).toMatchObject({ runner: 3, runtime: runnerKey(3), state: "WaitingForInput", local: { environment: "main", session: 4 } });
    const hostedItem: LocalSession = { runtime: runnerKey(3), environment: "cloud-main", session: { id: 9, group: null }, cloud: true };
    expect(hostedCloudItem(views, hostedItem)).toEqual({
      runtime: LOCAL,
      environment: "main",
      session: { id: 4, group: 2, cloud: { runner: 3 } },
      cloud: true,
    });
  });

  it("leaves a session opened elsewhere without a local placement", () => {
    const views = {
      [LOCAL]: { snapshot: { environments: [] } as unknown as Snapshot },
      [runnerKey(3)]: { snapshot: { hosted: [{ ...hosted, origin: null }] } as unknown as Snapshot },
    };
    expect(cloudSessions(views)[0]?.local).toBeUndefined();
  });
});

describe("cloud news", () => {
  const name = (runner: number) => (runner === 3 ? "Build box" : "other");

  it("maps every cloud news item to the desktop message", () => {
    const cases: Array<[CloudNews, string, string | undefined]> = [
      [{ news: "at_limit" }, "warning", "You already run as many cloud sessions as Settings allows; close one first"],
      [{ news: "runner_failed", runner: 3, reason: "no docker" }, "error", "The cloud session could not start on Build box: Failed: no docker"],
      [{ news: "preparing", runner: 3 }, "info", "Preparing the cloud session on Build box…"],
      [{ news: "hosted", runner: 3, slug: "app" }, "success", "The cloud session now runs on Build box"],
      [{ news: "pushed", branch: "krad/app" }, "success", "Pushed krad/app"],
      [{ news: "brought_home", branch: "krad/app" }, "success", "The branch is now a worktree group: krad/app"],
      [{ news: "result_failed", error: "no branch" }, "error", "no branch"],
    ];
    for (const [news, level, text] of cases) {
      const notice = cloudNewsNotice(news, name);
      expect(notice?.toast.level).toBe(level);
      expect(notice?.toast.text).toBe(text);
    }
    expect(cloudNewsNotice({ news: "request_opened", url: "https://example.test/pr" }, name)?.open).toBe("https://example.test/pr");
  });

  it("maps runner news and removal to toasts", () => {
    const notice = (news: RunnerNotice["news"]) => runnerNewsNotice({ runner: 3, news }, name);
    expect(notice({ news: "claude_token_kept" })).toEqual({ level: "success", text: "New Claude Code chats on Build box use the long-lived token" });
    expect(notice({ news: "sign_in_not_forwarded", message: "no browser" })).toEqual({ level: "warning", text: "no browser" });
    expect(runnerRemovedNotice({ runner: 3, problem: null })).toEqual({ level: "success", text: "Cloud runner removed" });
    expect(runnerRemovedNotice({ runner: 3, problem: "busy" })).toEqual({ level: "error", text: "busy" });
  });
});
