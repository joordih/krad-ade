import type { CodeHost } from "../../protocol/CodeHost";
import type { MergeRequest } from "../../protocol/MergeRequest";
import type { RequestDetailRead } from "../../protocol/RequestDetailRead";
import type { User } from "../../protocol/User";
import {
  approvalTally,
  mergeStatusLabel,
  pipelineLabel,
  readyValue,
  requestAuthor,
  requestNumber,
  requestStateLabel,
  requestStateTone,
  requestTitle,
  shortTime,
  type ReviewWords,
} from "../../state/review";
import { Icon } from "../primitives/Icon";
import { CiIcon } from "./ReviewList";
import { ReviewOverview } from "./ReviewOverview";
import { ReviewCommits } from "./ReviewCommits";
import { ReviewChanges } from "./ReviewChanges";
import { ReviewPipelines } from "./ReviewPipelines";
import type { AppState } from "../../state/store";
import type { RuntimeKey } from "../../state/runtimes";
import { REVIEW_TAB_LABEL, REVIEW_TABS, type ReviewActions, type ReviewTab } from "./types";

const BACK = "Back to the list";
const APPROVE = "Approve";
const REVOKE = "Revoke approval";
const MERGE = "Merge";

export function ReviewDetail({
  request,
  detail,
  words,
  host,
  me,
  tab,
  onTab,
  onBack,
  wide,
  canWrite,
  fixing,
  expanded,
  onExpand,
  actions,
  state,
  runtime,
}: {
  request: MergeRequest;
  detail: RequestDetailRead | undefined;
  words: ReviewWords;
  host: CodeHost;
  me: User | undefined;
  tab: ReviewTab;
  onTab: (tab: ReviewTab) => void;
  onBack: () => void;
  wide: boolean;
  canWrite: boolean;
  fixing: readonly number[];
  expanded: ReadonlySet<string>;
  onExpand: (id: string) => void;
  actions: ReviewActions;
  state: AppState;
  runtime: RuntimeKey;
}) {
  const approvals = readyValue(detail?.approvals);
  const commits = readyValue(detail?.commits) ?? [];
  const changes = readyValue(detail?.changes) ?? [];
  const pipelines = readyValue(detail?.pipelines) ?? [];
  const discussions = readyValue(detail?.discussions) ?? [];
  const tally = approvals ? approvalTally(approvals) : undefined;
  const approvedByMe = approvals?.approved_by.some((approval) => approval.user.id === me?.id) ?? false;
  const pipeline = request.head_pipeline?.status ?? null;
  const mergeable = request.state === "Opened" && request.detailed_merge_status === "Mergeable";
  const tone = requestStateTone(request.state);

  const counts: Record<ReviewTab, number | undefined> = {
    overview: undefined,
    commits: commits.length,
    changes: changes.length,
    pipelines: pipelines.length,
  };

  function header() {
    return (
      <header className="review-detail-head">
        <div className="review-detail-title">
          {!wide && (
            <button className="round" type="button" title={BACK} aria-label={BACK} onClick={onBack}>
              <Icon name="arrow-left-01" size="sm" />
            </button>
          )}
          <span className="review-iid">{requestNumber(host, request.iid)}</span>
          <h2>{requestTitle(request)}</h2>
        </div>
        <div className="review-detail-actions">
          <a className="button review-open-web" href={request.web_url} target="_blank" rel="noreferrer">
            <Icon name="square-arrow-up-right" size="sm" />
            {words.openWeb}
          </a>
          {canWrite && request.state === "Opened" && (
            <button className="button" type="button" onClick={approvedByMe ? actions.revoke : actions.approve}>
              <Icon name="thumbs-up" size="sm" />
              {approvedByMe ? REVOKE : APPROVE}
            </button>
          )}
          {canWrite && request.state === "Opened" && tab !== "overview" && mergeable && (
            <button
              className="button primary"
              type="button"
              onClick={() => actions.merge({ sha: request.sha, squash: false, should_remove_source_branch: true })}
            >
              <Icon name="git-merge" size="sm" />
              {MERGE}
            </button>
          )}
        </div>
      </header>
    );
  }

  function meta() {
    return (
      <div className="review-meta">
        <span className={`review-state ${tone}`}>{requestStateLabel(request.state)}</span>
        <span className="review-branches">
          <span className="review-branch-chip" title={request.source_branch}>
            {request.source_branch}
          </span>
          <Icon name="arrow-right-01" size="xs" tone="muted" />
          <span className="review-branch-chip" title={request.target_branch}>
            {request.target_branch}
          </span>
        </span>
        <span className="review-meta-item">{`${requestAuthor(request)} · ${shortTime(request.created_at)}`}</span>
        <span className="review-meta-item">
          <CiIcon status={pipeline} size="xs" />
          {pipelineLabel(pipeline)}
        </span>
        {tally && (
          <span className="review-meta-item">
            <Icon name="thumbs-up" size="xs" tone="muted" />
            {`${tally.given} of ${tally.needed} approvals`}
          </span>
        )}
        {request.detailed_merge_status && (
          <span className="review-meta-item">{mergeStatusLabel(request.detailed_merge_status, words)}</span>
        )}
      </div>
    );
  }

  function tabs() {
    return (
      <nav className="review-tabs" aria-label="Review">
        {REVIEW_TABS.map((option) => (
          <button
            key={option}
            className={`review-tab${option === tab ? " active" : ""}`}
            type="button"
            aria-selected={option === tab}
            onClick={() => onTab(option)}
          >
            {REVIEW_TAB_LABEL[option]}
            {counts[option] !== undefined && (counts[option] ?? 0) > 0 && (
              <span className="review-tab-count">{counts[option]}</span>
            )}
          </button>
        ))}
      </nav>
    );
  }

  function body() {
    switch (tab) {
      case "overview":
        return (
          <div className="review-detail-scroll">
            <ReviewOverview
              request={request}
              detail={detail}
              words={words}
              canWrite={canWrite}
              me={me}
              fixing={fixing}
              expanded={expanded}
              onExpand={onExpand}
              actions={actions}
              wide={wide}
            />
          </div>
        );
      case "commits":
        return (
          <div className="review-detail-scroll">
            <ReviewCommits commits={detail?.commits} />
          </div>
        );
      case "changes":
        return (
          <ReviewChanges
            changes={changes}
            discussions={discussions}
            words={words}
            canWrite={canWrite}
            wide={wide}
            state={state}
            runtime={runtime}
            expanded={expanded}
            onExpand={onExpand}
            actions={actions}
          />
        );
      case "pipelines":
        return (
          <div className="review-detail-scroll">
            <ReviewPipelines pipelines={detail?.pipelines} words={words} />
          </div>
        );
    }
  }

  return (
    <section className="review-detail">
      <div className="review-detail-top">
        {header()}
        {meta()}
        {tabs()}
      </div>
      {body()}
    </section>
  );
}
