import type { Commit } from "../../protocol/Commit";
import type { Fetched } from "../../protocol/Fetched";
import { fetchedFailure, readyValue, shortTime } from "../../state/review";

const EMPTY = "No commits.";
const LOADING = "Loading…";
const SHORT_SHA = 8;

export function ReviewCommits({ commits }: { commits: Fetched<Commit[]> | undefined }) {
  const list = readyValue(commits);
  const failure = fetchedFailure(commits);
  if (failure) return <p className="empty review-tab-empty">{failure}</p>;
  if (!list) return <p className="empty review-tab-empty">{LOADING}</p>;
  if (list.length === 0) return <p className="empty review-tab-empty">{EMPTY}</p>;
  return (
    <ol className="review-commits">
      {list.map((commit) => (
        <li key={commit.id} className="review-commit">
          <span className="review-commit-title">{commit.title}</span>
          <span className="review-commit-meta">
            {commit.short_id || commit.id.slice(0, SHORT_SHA)}
            {` · ${commit.author_name}`}
            {commit.authored_date ? ` · ${shortTime(commit.authored_date)}` : ""}
          </span>
        </li>
      ))}
    </ol>
  );
}
