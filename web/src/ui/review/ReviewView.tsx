import { useEffect, useMemo, useRef, useState } from "react";
import type { JobId } from "../../protocol/JobId";
import type { MergeOptions } from "../../protocol/MergeOptions";
import type { MergeRequest } from "../../protocol/MergeRequest";
import type { User } from "../../protocol/User";
import { defaultChatHarness } from "../../state/harnesses";
import {
  approveReviewCommand,
  cancelCodeHostCommand,
  checkCodeHostCommand,
  commentReviewCommand,
  connectReviewCommand,
  detailReviewCommand,
  factsReviewCommand,
  fixJobCommand,
  listReviewCommand,
  mergeReviewCommand,
  probeReviewCommand,
  replyReviewCommand,
  resolveReviewCommand,
  revokeReviewCommand,
  signInCodeHostCommand,
  signOutCodeHostCommand,
} from "../../state/commands/review";
import { confirmDialog } from "../../state/dialogs";
import {
  EMPTY_REVIEW,
  fetchedFailure,
  filterQuery,
  fixNotice,
  readyValue,
  requestNumber,
  requestRef,
  reviewAllows,
  reviewKey,
  reviewWords,
  visibleRequests,
  type ReviewFilter,
  type ReviewSort,
} from "../../state/review";
import { groupsOf } from "../../state/sessions";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { pushToast, messageOf } from "../../state/toasts";
import { sendCommand } from "../primitives/send";
import { ReviewDetail } from "./ReviewDetail";
import { ReviewList } from "./ReviewList";
import { ReviewSignIn } from "./ReviewSignIn";
import type { ReviewActions, ReviewTab } from "./types";
import type { ReviewEditCommand } from "../../state/commands/review";

const FACTS_LIMIT = 50;
const NO_GROUP = "No group selected";
const NO_GROUP_DETAIL = "Review lists the merge requests of a group's GitHub or GitLab project. Pick a group in the sidebar.";
const WITHHELD = "This group is not on a code host";
const WITHHELD_DETAIL = "Review needs a GitHub or GitLab remote. Change the group's remote or pick another group.";
const BACK = "Back to sessions";
const SIGNED_IN = "Signed in to";
const MERGE_QUESTION = "Merge this";
const MERGE_DETAIL = "The branch is merged on the code host. This cannot be undone.";
const SIGN_OUT_QUESTION = "Sign out of";
const SIGN_OUT_DETAIL = "Review stops working until you sign in again.";
const COPIED = "Code copied. Paste it on the page that just opened.";
const COPY_FAILED = "Could not copy the code.";

export function ReviewView({
  store,
  state,
  environment,
  group,
  wide,
  onClose,
}: {
  store: AppStore;
  state: AppState;
  environment: string;
  group: number | undefined;
  wide: boolean;
  onClose: () => void;
}) {
  const groups = useMemo(
    () =>
      groupsOf(state, environment).flatMap((item) =>
        item.group ? [{ id: item.group.id, name: item.group.name, root: item.group.root }] : [],
      ),
    [state, environment],
  );
  const [groupId, setGroupId] = useState<number | undefined>(group ?? groups[0]?.id);
  const [filter, setFilter] = useState<ReviewFilter>("open");
  const [sort, setSort] = useState<ReviewSort>("newest");
  const [search, setSearch] = useState("");
  const [selectedIid, setSelectedIid] = useState<number>();
  const [tab, setTab] = useState<ReviewTab>("overview");
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(() => new Set());
  const [pendingFix, setPendingFix] = useState<JobId[]>([]);
  const [refresh, setRefresh] = useState(0);

  useEffect(() => {
    setGroupId(group ?? groups[0]?.id);
  }, [environment, group]);

  const chosen = groups.find((item) => item.id === groupId) ?? groups[0];
  const root = chosen?.root;
  const key = root ? reviewKey(environment, root) : undefined;
  const review = (key ? state.views[LOCAL]?.reviews[key] : undefined) ?? EMPTY_REVIEW;
  const host = review.connection.state === "ready" ? review.connection.host : (review.probed ?? "Gitlab");
  const words = reviewWords(host);
  const login = state.views[LOCAL]?.logins[host];
  const me: User | undefined = review.connection.state === "ready" ? review.connection.me : undefined;
  const canWrite = reviewAllows(store.client(LOCAL)?.permissions ?? []);
  const requestNoun = host === "Github" ? "pull request" : "merge request";

  const probedFor = useRef("");
  const connectedFor = useRef("");
  const autoConnected = useRef("");
  const listedFor = useRef("");
  const factsFor = useRef("");
  const detailFor = useRef("");
  const seenWrite = useRef<number | undefined>(undefined);
  const seenFix = useRef<number | undefined>(undefined);

  useEffect(() => {
    setSelectedIid(undefined);
    setTab("overview");
    setExpanded(new Set());
  }, [root]);

  useEffect(() => {
    if (!root || probedFor.current === root) return;
    probedFor.current = root;
    sendCommand(store, LOCAL, probeReviewCommand(environment, root));
  }, [root, environment, store]);

  const checkedHost = useRef("");
  useEffect(() => {
    if (!root || review.probed === undefined || review.probed === null || checkedHost.current === host) return;
    checkedHost.current = host;
    sendCommand(store, LOCAL, checkCodeHostCommand(host));
  }, [root, host, review.probed, store]);

  useEffect(() => {
    if (!root || review.connection.state !== "idle" || connectedFor.current === root) return;
    connectedFor.current = root;
    sendCommand(store, LOCAL, connectReviewCommand(environment, root));
  }, [root, environment, review.connection.state, store]);

  useEffect(() => {
    if (login?.login !== "signed_in" || !root || review.connection.state === "ready") return;
    if (review.connection.state === "idle" || review.connection.state === "connecting") return;
    const stamp = `${root}:${login.username ?? ""}`;
    if (autoConnected.current === stamp) return;
    autoConnected.current = stamp;
    sendCommand(store, LOCAL, connectReviewCommand(environment, root));
  }, [login, root, environment, review.connection.state, store]);

  useEffect(() => {
    if (login?.login === "signed_out") autoConnected.current = "";
  }, [login]);

  useEffect(() => {
    if (review.connection.state === "ready") return;
    listedFor.current = "";
    factsFor.current = "";
    detailFor.current = "";
  }, [review.connection.state]);

  const listKey = root
    ? `${root}:${filter}:${review.connection.state === "ready" ? review.connection.me.id : 0}:${refresh}`
    : "";

  useEffect(() => {
    if (!root || review.connection.state !== "ready" || listedFor.current === listKey) return;
    listedFor.current = listKey;
    sendCommand(store, LOCAL, listReviewCommand(environment, root, filterQuery(filter, review.connection.me.id)));
  }, [listKey, root, filter, review.connection.state, environment, store]);

  const listed = readyValue(review.listed);
  const listedRequests = listed?.requests ?? [];
  const project = listed?.project;

  const factsKey = listed
    ? `${root}:${refresh}:${listedRequests
        .slice(0, FACTS_LIMIT)
        .map((request) => request.iid)
        .join(",")}`
    : "";

  useEffect(() => {
    if (!root || !listed || factsKey === factsFor.current) return;
    factsFor.current = factsKey;
    sendCommand(
      store,
      LOCAL,
      factsReviewCommand(
        environment,
        root,
        listed.project,
        listedRequests.slice(0, FACTS_LIMIT).map((request) => request.iid),
      ),
    );
  }, [root, listed, factsKey, listedRequests, environment, store]);

  const detailKey = root && selectedIid !== undefined ? `${root}:${selectedIid}:${refresh}` : "";

  useEffect(() => {
    if (!root || selectedIid === undefined || detailFor.current === detailKey) return;
    detailFor.current = detailKey;
    sendCommand(store, LOCAL, detailReviewCommand(environment, root, { project: project ?? "", iid: selectedIid }));
  }, [root, selectedIid, detailKey, project, environment, store]);

  const detail = review.detail?.iid === selectedIid ? review.detail : undefined;
  const request =
    (detail ? readyValue(detail.request) : undefined) ?? listedRequests.find((item) => item.iid === selectedIid);

  useEffect(() => {
    if (!review.lastWrite || seenWrite.current === review.lastWrite.request) return;
    seenWrite.current = review.lastWrite.request;
    if (review.lastWrite.failure) {
      pushToast({ level: "error", text: review.lastWrite.failure });
      return;
    }
    pushToast({ level: "success", text: `Sent to ${words.hostLabel}` });
    setRefresh((value) => value + 1);
  }, [review.lastWrite, words.hostLabel]);

  useEffect(() => {
    if (!review.lastFix || seenFix.current === review.lastFix.request) return;
    seenFix.current = review.lastFix.request;
    setPendingFix((known) => known.filter((job) => job !== review.lastFix?.job));
    const notice = fixNotice(review.lastFix.fix);
    pushToast({ level: notice.level, text: notice.text });
  }, [review.lastFix]);

  const requests = useMemo(
    () => visibleRequests(listedRequests, search, sort),
    [listedRequests, search, sort],
  );
  const fixing = [...review.fixing, ...pendingFix.filter((job) => !review.fixing.includes(job))];

  function openRequest(next: MergeRequest) {
    setSelectedIid(next.iid);
    setTab("overview");
  }

  function toggleExpanded(id: string) {
    setExpanded((known) => {
      const next = new Set(known);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  const target = request && project ? requestRef(project, request) : undefined;

  function write(command: ReviewEditCommand | undefined) {
    if (!root || !canWrite) return;
    sendCommand(store, LOCAL, command);
  }

  function lineComment(path: string, line: number, body: string) {
    if (!target) return;
    const quote = `${path}:${line}\n\n${body}`;
    write(commentReviewCommand(environment, root ?? "", target, quote));
  }

  async function merge(options: MergeOptions) {
    if (!root || !target || !request || !canWrite) return;
    const confirmed = await confirmDialog({
      title: `${MERGE_QUESTION} ${requestNoun}?`,
      detail: `${requestNumber(host, request.iid)} ${request.title}\n\n${request.source_branch} → ${request.target_branch}\n\n${MERGE_DETAIL}`,
      confirmLabel: "Merge",
      tone: "destructive",
    });
    if (!confirmed) return;
    write(mergeReviewCommand(environment, root, target, options));
  }

  async function signOut() {
    if (!canWrite) return;
    const confirmed = await confirmDialog({
      title: `${SIGN_OUT_QUESTION} ${words.hostLabel}?`,
      detail: SIGN_OUT_DETAIL,
      confirmLabel: "Sign out",
      tone: "destructive",
    });
    if (!confirmed) return;
    autoConnected.current = "";
    connectedFor.current = "";
    listedFor.current = "";
    factsFor.current = "";
    detailFor.current = "";
    sendCommand(store, LOCAL, signOutCodeHostCommand(host));
    if (root) sendCommand(store, LOCAL, connectReviewCommand(environment, root));
  }

  function copyCode(code: string) {
    navigator.clipboard.writeText(code).then(
      () => pushToast({ level: "success", text: COPIED }),
      () => pushToast({ level: "error", text: COPY_FAILED }),
    );
  }

  function openPage(page: string) {
    window.open(page, "_blank", "noopener,noreferrer");
  }

  const actions: ReviewActions = {
    comment: (body) => {
      if (target) write(commentReviewCommand(environment, root ?? "", target, body));
    },
    reply: (discussion, body) => {
      if (target) write(replyReviewCommand(environment, root ?? "", target, discussion, body));
    },
    resolve: (discussion) => {
      if (target) write(resolveReviewCommand(environment, root ?? "", target, discussion));
    },
    lineComment,
    approve: () => {
      if (target) write(approveReviewCommand(environment, root ?? "", target));
    },
    revoke: () => {
      if (target) write(revokeReviewCommand(environment, root ?? "", target));
    },
    merge: (options) => {
      void merge(options);
    },
    fixJob: (job) => {
      if (!root || !target) return;
      setPendingFix((known) => [...known, job]);
      store
        .send(
          LOCAL,
          fixJobCommand(
            environment,
            root,
            target,
            job,
            defaultChatHarness(state.views[LOCAL]?.snapshot?.settings),
          ),
        )
        .catch((error: unknown) => {
          setPendingFix((known) => known.filter((id) => id !== job));
          pushToast({ level: "error", text: messageOf(error) });
        });
    },
  };

  function emptyCard(title: string, detail: string) {
    return (
      <div className="review-empty">
        <div className="review-empty-card">
          <h2>{title}</h2>
          <p className="detail">{detail}</p>
          <button className="button" type="button" onClick={onClose}>
            {BACK}
          </button>
        </div>
      </div>
    );
  }

  function frame() {
    if (!root || !chosen) return emptyCard(NO_GROUP, NO_GROUP_DETAIL);
    if (review.probed === null) return emptyCard(WITHHELD, WITHHELD_DETAIL);
    if (review.connection.state === "signed_out" || review.connection.state === "failed") {
      return (
        <ReviewSignIn
          hostLabel={words.hostLabel}
          words={words}
          connection={review.connection}
          login={login}
          canWrite={canWrite}
          onSignIn={() => sendCommand(store, LOCAL, signInCodeHostCommand(host))}
          onRetry={() => {
            connectedFor.current = "";
            autoConnected.current = "";
            sendCommand(store, LOCAL, connectReviewCommand(environment, root));
          }}
          onCancel={() => sendCommand(store, LOCAL, cancelCodeHostCommand(host))}
          onOpen={openPage}
          onCopy={copyCode}
          onSignOut={() => {
            void signOut();
          }}
        />
      );
    }
    if (review.connection.state !== "ready") {
      return (
        <div className="review-empty">
          <div className="review-empty-card">
            <h2>{words.connecting}</h2>
            <p className="detail">{login?.login === "signed_in" ? `${SIGNED_IN} ${words.hostLabel}` : words.loading}</p>
          </div>
        </div>
      );
    }
    return (
      <div className={`review-frame${request && !wide ? " detail-only" : ""}`}>
        {(!request || wide) && (
          <ReviewList
            words={words}
            host={host}
            project={project}
            requests={requests}
            facts={review.facts}
            loading={!review.listed}
            failure={fetchedFailure(review.listed)}
            filter={filter}
            count={listedRequests.length}
            search={search}
            sort={sort}
            selectedIid={selectedIid}
            groups={groups}
            groupId={chosen.id}
            onGroup={setGroupId}
            onFilter={setFilter}
            onSearch={setSearch}
            onSort={setSort}
            onSelect={openRequest}
            onRefresh={() => setRefresh((value) => value + 1)}
            onSignOut={() => {
              void signOut();
            }}
            username={login?.login === "signed_in" ? login.username : null}
            canWrite={canWrite}
          />
        )}
        {request ? (
          <ReviewDetail
            request={request}
            detail={detail}
            words={words}
            host={host}
            me={me}
            tab={tab}
            onTab={setTab}
            onBack={() => setSelectedIid(undefined)}
            wide={wide}
            canWrite={canWrite}
            fixing={fixing}
            expanded={expanded}
            onExpand={toggleExpanded}
            actions={actions}
            state={state}
            runtime={LOCAL}
          />
        ) : (
          wide && (
            <div className="review-placeholder">
              <div className="empty">
                <strong>{words.noneOpen}</strong>
                <span className="detail">{words.noneOpenDetail}</span>
              </div>
            </div>
          )
        )}
      </div>
    );
  }

  return <main className="main review-main">{frame()}</main>;
}
