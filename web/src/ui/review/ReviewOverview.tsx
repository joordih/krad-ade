import { useState } from "react";
import Markdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type { Job } from "../../protocol/Job";
import type { MergeRequest } from "../../protocol/MergeRequest";
import type { MergeOptions } from "../../protocol/MergeOptions";
import type { RequestDetailRead } from "../../protocol/RequestDetailRead";
import type { User } from "../../protocol/User";
import {
  approvalTally,
  failedJobs,
  fetchedFailure,
  jobsInStage,
  mergeStatusLabel,
  readyValue,
  runTime,
  stages,
  threadPlacement,
  unresolvedThreads,
  type ReviewWords,
} from "../../state/review";
import type { ReviewActions } from "./types";
import { CiIcon } from "./ReviewList";
import { AuthorBadge, ReviewThread } from "./ReviewThread";
import { Icon } from "../primitives/Icon";

const DESCRIPTION = "Description";
const NO_DESCRIPTION = "No description.";
const DISCUSSIONS = "Discussions";
const NO_COMMENTS = "No comments yet.";
const APPROVALS = "Approvals";
const NO_APPROVALS = "No approvals yet.";
const LOADING_TEXT = "Loading…";
const MERGE_READY = "Ready to merge";
const DELETE_BRANCH = "Delete the source branch";
const SQUASH = "Squash commits";
const MERGE = "Merge";
const MERGE_NOTE = "Move its task to Done yourself after the merge; tasks are not linked to merge requests.";
const READ_ONLY = "read only";
const FIX = "Fix with agent";
const FIX_TITLE = "Send the failing step's log to the agent working on this branch";
const READING = "Reading the log…";
const REMARK_PLUGINS = [remarkGfm];

function squashLabel(count: number): string {
  if (count <= 0) return SQUASH;
  return count === 1 ? "Squash 1 commit" : `Squash ${count} commits`;
}

function PipelineCard({
  request,
  jobs,
  failure,
  loading,
  fixing,
  canWrite,
  actions,
  words,
}: {
  request: MergeRequest;
  jobs: Job[];
  failure: string | undefined;
  loading: boolean;
  fixing: readonly number[];
  canWrite: boolean;
  actions: ReviewActions;
  words: ReviewWords;
}) {
  const stageList = stages(jobs);
  const failed = failedJobs(jobs);
  const pipeline = request.head_pipeline;
  return (
    <section className="review-card">
      <header className="review-card-head">
        <h3>{pipeline ? `Pipeline #${pipeline.id}` : "Pipeline"}</h3>
        <span className="review-card-meta">{runTime(pipeline?.duration) ?? READ_ONLY}</span>
      </header>
      {failure && <p className="detail">{failure}</p>}
      {loading && <p className="detail">{LOADING_TEXT}</p>}
      {!failure && !loading && jobs.length === 0 && <p className="detail">{words.noPipeline}</p>}
      {stageList.length > 0 && (
        <ul className="review-stages">
          {stageList.map((stage) => {
            const count = jobsInStage(jobs, stage.name).length;
            return (
              <li key={stage.name} className="review-stage">
                <CiIcon status={stage.status} size="sm" />
                <span className="review-stage-name">{stage.name}</span>
                <span className="review-stage-meta">{count === 1 ? "1 job" : `${count} jobs`}</span>
              </li>
            );
          })}
        </ul>
      )}
      {failed.length > 0 && (
        <ul className="review-failed-jobs">
          {failed.map((job) => (
            <li key={job.id} className="review-failed-job">
              <span className="review-failed-name" title={job.name}>
                {job.name}
              </span>
              {canWrite &&
                (fixing.includes(job.id) ? (
                  <span className="detail">{READING}</span>
                ) : (
                  <button className="button" type="button" title={FIX_TITLE} onClick={() => actions.fixJob(job.id)}>
                    {FIX}
                  </button>
                ))}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export function ReviewOverview({
  request,
  detail,
  words,
  canWrite,
  me,
  fixing,
  expanded,
  onExpand,
  actions,
  wide,
}: {
  request: MergeRequest;
  detail: RequestDetailRead | undefined;
  words: ReviewWords;
  canWrite: boolean;
  me: User | undefined;
  fixing: readonly number[];
  expanded: ReadonlySet<string>;
  onExpand: (id: string) => void;
  actions: ReviewActions;
  wide: boolean;
}) {
  const [comment, setComment] = useState("");
  const [deleteBranch, setDeleteBranch] = useState(true);
  const [squash, setSquash] = useState(false);
  const discussions = readyValue(detail?.discussions) ?? [];
  const approvals = readyValue(detail?.approvals);
  const jobs = readyValue(detail?.jobs) ?? [];
  const commits = readyValue(detail?.commits) ?? [];
  const loading = detail === undefined;
  const unresolved = unresolvedThreads(discussions);
  const mergeable = request.state === "Opened" && request.detailed_merge_status === "Mergeable";
  const tally = approvals ? approvalTally(approvals) : undefined;

  function sendComment() {
    const body = comment.trim();
    if (body === "") return;
    actions.comment(body);
    setComment("");
  }

  function merge() {
    const options: MergeOptions = {
      sha: request.sha,
      squash,
      should_remove_source_branch: deleteBranch,
    };
    actions.merge(options);
  }

  return (
    <div className="review-overview">
      <div className="review-overview-main">
        <section className="review-section">
          <h3>{DESCRIPTION}</h3>
          {request.description ? (
            <div className="review-markdown">
              <Markdown remarkPlugins={REMARK_PLUGINS}>{request.description}</Markdown>
            </div>
          ) : (
            <p className="detail">{NO_DESCRIPTION}</p>
          )}
        </section>

        <section className="review-section">
          <h3>
            {DISCUSSIONS}
            {unresolved.length > 0 && <span className="review-section-count">{` · ${unresolved.length} unresolved`}</span>}
          </h3>
          {loading ? (
            <p className="detail">{LOADING_TEXT}</p>
          ) : discussions.length === 0 ? (
            <p className="detail">{NO_COMMENTS}</p>
          ) : (
            <div className="review-threads">
              {discussions.map((discussion) => (
                <ReviewThread
                  key={discussion.id}
                  discussion={discussion}
                  placement={threadPlacement(discussion)}
                  expanded={expanded.has(discussion.id)}
                  canWrite={canWrite}
                  wide={wide}
                  onToggle={() => onExpand(discussion.id)}
                  onReply={(body) => actions.reply(discussion.id, body)}
                  onResolve={() => actions.resolve(discussion.id)}
                />
              ))}
            </div>
          )}
        </section>

        {canWrite && (
          <section className="review-comment-box">
            <textarea
              className="review-comment-input"
              value={comment}
              rows={2}
              placeholder={words.draftPlaceholder}
              aria-label={words.draftPlaceholder}
              onChange={(event) => setComment(event.target.value)}
            />
            <div className="review-comment-actions">
              <button className="button" type="button" disabled={comment.trim() === ""} onClick={sendComment}>
                Comment
              </button>
            </div>
          </section>
        )}
      </div>

      <aside className="review-overview-side">
        {request.state === "Opened" && (
          <section className="review-card">
            <header className="review-card-head">
              <span className="review-merge-badge">
                <Icon name="git-merge" size="sm" tone={mergeable ? "accent" : "muted"} />
              </span>
              <h3>{mergeable ? MERGE_READY : mergeStatusLabel(request.detailed_merge_status, words)}</h3>
            </header>
            <label className="review-check">
              <input type="checkbox" checked={deleteBranch} onChange={(event) => setDeleteBranch(event.target.checked)} />
              <span>{DELETE_BRANCH}</span>
            </label>
            <label className="review-check">
              <input type="checkbox" checked={squash} onChange={(event) => setSquash(event.target.checked)} />
              <span>{squashLabel(commits.length)}</span>
            </label>
            {canWrite && mergeable && (
              <button className="button primary review-merge" type="button" onClick={merge}>
                <Icon name="git-merge" size="sm" />
                {MERGE}
              </button>
            )}
            <p className="detail">{MERGE_NOTE}</p>
          </section>
        )}

        <section className="review-card">
          <header className="review-card-head">
            <h3>{APPROVALS}</h3>
            {tally && <span className="review-card-meta">{`${tally.given} of ${tally.needed}`}</span>}
          </header>
          {loading ? (
            <p className="detail">{LOADING_TEXT}</p>
          ) : !approvals || approvals.approved_by.length === 0 ? (
            <p className="detail">{NO_APPROVALS}</p>
          ) : (
            <ul className="review-approvers">
              {approvals.approved_by.map((approval) => (
                <li key={approval.user.id}>
                  <AuthorBadge user={approval.user} />
                  {approval.user.id === me?.id && <span className="review-tag">You</span>}
                </li>
              ))}
            </ul>
          )}
        </section>

        <PipelineCard
          request={request}
          jobs={jobs}
          failure={fetchedFailure(detail?.jobs)}
          loading={detail?.jobs === undefined}
          fixing={fixing}
          canWrite={canWrite}
          actions={actions}
          words={words}
        />
      </aside>
    </div>
  );
}
