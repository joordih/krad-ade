import type { Fetched } from "../../protocol/Fetched";
import type { Pipeline } from "../../protocol/Pipeline";
import { ciMark, fetchedFailure, readyValue, runTime, shortTime, type ReviewWords } from "../../state/review";
import { CiIcon } from "./ReviewList";

const LOADING = "Loading…";
const SHORT_SHA = 8;

export function ReviewPipelines({
  pipelines,
  words,
}: {
  pipelines: Fetched<Pipeline[]> | undefined;
  words: ReviewWords;
}) {
  const list = readyValue(pipelines);
  const failure = fetchedFailure(pipelines);
  if (failure) return <p className="empty review-tab-empty">{failure}</p>;
  if (!list) return <p className="empty review-tab-empty">{LOADING}</p>;
  if (list.length === 0) return <p className="empty review-tab-empty">{words.noPipelines}</p>;
  return (
    <ol className="review-pipelines">
      {list.map((pipeline) => {
        const mark = ciMark(pipeline.status);
        const time = runTime(pipeline.duration);
        const meta = [
          pipeline.git_ref,
          pipeline.sha.slice(0, SHORT_SHA),
          pipeline.created_at ? shortTime(pipeline.created_at) : undefined,
          time,
        ]
          .filter(Boolean)
          .join(" · ");
        return (
          <li key={pipeline.id} className="review-pipeline">
            <CiIcon status={pipeline.status} size="sm" />
            <span className={`review-pipeline-status ${mark.tone}`}>{mark.label}</span>
            <span className="review-pipeline-id">{`#${pipeline.id}`}</span>
            <span className="review-pipeline-meta">{meta}</span>
          </li>
        );
      })}
    </ol>
  );
}
