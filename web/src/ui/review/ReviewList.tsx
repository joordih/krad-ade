import type { CodeHost } from "../../protocol/CodeHost";
import type { MergeRequest } from "../../protocol/MergeRequest";
import type { RowFacts } from "../../protocol/RowFacts";
import {
  approvalTally,
  ciMark,
  filterCountLabel,
  requestAuthor,
  requestNumber,
  requestTitle,
  REVIEW_FILTER_LABEL,
  REVIEW_FILTERS,
  type ReviewFilter,
  type ReviewSort,
  type ReviewWords,
} from "../../state/review";
import { Icon } from "../primitives/Icon";
import { Select } from "../primitives/Select";

const SEARCH = "Search by title, author, branch or number…";
const SIGN_OUT = "Sign out";
const CONNECTED = "Connected to";
const NEWEST = "Newest first";
const OLDEST = "Oldest first";
const MATCHES = "Nothing matches this filter in the group's project.";
const NO_GROUP = "No group selected";

export function CiIcon({ status, size = "sm" }: { status: RowFacts["pipeline"]; size?: "xs" | "sm" }) {
  const mark = ciMark(status);
  return (
    <span className={`review-ci ${mark.tone}`} title={mark.label}>
      <Icon name={mark.icon} size={size} spins={mark.spins} />
    </span>
  );
}

export function ReviewList({
  words,
  host,
  project,
  requests,
  facts,
  loading,
  failure,
  filter,
  count,
  search,
  sort,
  selectedIid,
  groups,
  groupId,
  onGroup,
  onFilter,
  onSearch,
  onSort,
  onSelect,
  onRefresh,
  onSignOut,
  username,
  canWrite,
}: {
  words: ReviewWords;
  host: CodeHost;
  project: string | undefined;
  requests: readonly MergeRequest[];
  facts: Record<number, RowFacts>;
  loading: boolean;
  failure: string | undefined;
  filter: ReviewFilter;
  count: number;
  search: string;
  sort: ReviewSort;
  selectedIid: number | undefined;
  groups: Array<{ id: number; name: string }>;
  groupId: number | undefined;
  onGroup: (id: number) => void;
  onFilter: (filter: ReviewFilter) => void;
  onSearch: (search: string) => void;
  onSort: (sort: ReviewSort) => void;
  onSelect: (request: MergeRequest) => void;
  onRefresh: () => void;
  onSignOut: () => void;
  username: string | null;
  canWrite: boolean;
}) {
  function body() {
    if (loading) return <p className="empty review-list-empty">{words.loading}</p>;
    if (failure) return <p className="empty review-list-empty">{failure}</p>;
    if (requests.length === 0) {
      return (
        <div className="empty review-list-empty">
          <strong>{words.empty}</strong>
          <span className="detail">{MATCHES}</span>
        </div>
      );
    }
    return requests.map((request) => {
      const row = facts[request.iid];
      const pipeline = row?.pipeline ?? request.head_pipeline?.status ?? null;
      const tally = row ? approvalTally(row.approvals) : undefined;
      return (
        <button
          key={request.iid}
          className={`review-row${request.iid === selectedIid ? " active" : ""}`}
          type="button"
          aria-current={request.iid === selectedIid}
          onClick={() => onSelect(request)}
        >
          <span className="review-row-title">
            <span className="review-iid">{requestNumber(host, request.iid)}</span>
            <span className="review-row-name">{requestTitle(request)}</span>
          </span>
          <span className="review-row-meta">
            <span className="review-branch" title={request.source_branch}>
              <Icon name="git-branch" size="xs" tone="muted" />
              <span>{request.source_branch}</span>
            </span>
            <CiIcon status={pipeline} size="xs" />
            {tally && (
              <span className="review-fact" title={`${tally.given} of ${tally.needed} approvals`}>
                <Icon name="thumbs-up" size="xs" tone="muted" />
                <span>{`${tally.given}/${tally.needed}`}</span>
              </span>
            )}
            {request.user_notes_count > 0 && (
              <span className="review-fact" title={`${request.user_notes_count} comments`}>
                <Icon name="comment-01" size="xs" tone="muted" />
                <span>{request.user_notes_count}</span>
              </span>
            )}
            <span className="review-row-author">{requestAuthor(request)}</span>
          </span>
        </button>
      );
    });
  }

  return (
    <section className="review-list" aria-label={words.requests}>
      <header className="review-list-head">
        <div className="review-list-title">
          <Icon name="git-pull-request" size="sm" tone="muted" />
          <div className="review-list-title-text">
            <h2>{words.requests}</h2>
            <span className="review-project">{project ?? NO_GROUP}</span>
          </div>
        </div>
        <button className="round" type="button" title={words.reload} aria-label={words.reload} onClick={onRefresh}>
          <Icon name="refresh" size="sm" />
        </button>
      </header>
      {groups.length > 1 && (
        <label className="review-group-field">
          <span className="review-field-label">Group</span>
          <Select
            className="review-group"
            value={groupId ?? ""}
            onChange={(event) => onGroup(Number(event.target.value))}
          >
            {groups.map((group) => (
              <option key={group.id} value={group.id}>
                {group.name}
              </option>
            ))}
          </Select>
        </label>
      )}
      <div className="review-filters" role="tablist" aria-label="Request state">
        {REVIEW_FILTERS.map((option) => (
          <button
            key={option}
            className={`review-filter${option === filter ? " active" : ""}`}
            type="button"
            role="tab"
            aria-selected={option === filter}
            onClick={() => onFilter(option)}
          >
            {option === filter ? filterCountLabel(option, count) : REVIEW_FILTER_LABEL[option]}
          </button>
        ))}
      </div>
      <div className="review-search">
        <Icon name="search-01" size="sm" tone="muted" />
        <input
          className="review-search-input"
          value={search}
          placeholder={SEARCH}
          aria-label={SEARCH}
          onChange={(event) => onSearch(event.target.value)}
        />
        <button
          className="round"
          type="button"
          title={sort === "newest" ? NEWEST : OLDEST}
          aria-label={sort === "newest" ? NEWEST : OLDEST}
          onClick={() => onSort(sort === "newest" ? "oldest" : "newest")}
        >
          <Icon name={sort === "newest" ? "arrow-down-01" : "arrow-up-01"} size="sm" />
        </button>
      </div>
      <div className="review-list-body">{body()}</div>
      <footer className="review-list-foot">
        <span className="review-account">
          <span className="review-account-dot" aria-hidden="true" />
          {username ? (
            <span className="review-account-id">
              <span className="review-account-name mono" title={`@${username}`}>
                {`@${username}`}
              </span>
              <span className="review-account-host">{words.hostLabel}</span>
            </span>
          ) : (
            <span className="review-account-name" title={`${CONNECTED} ${words.hostLabel}`}>
              {`${CONNECTED} ${words.hostLabel}`}
            </span>
          )}
        </span>
        {canWrite && (
          <button
            className="review-signout"
            type="button"
            title={`${SIGN_OUT} ${words.hostLabel}`}
            aria-label={`${SIGN_OUT} ${words.hostLabel}`}
            onClick={onSignOut}
          >
            {SIGN_OUT}
          </button>
        )}
      </footer>
    </section>
  );
}
