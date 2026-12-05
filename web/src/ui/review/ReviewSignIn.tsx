import type { LoginState } from "../../protocol/LoginState";
import type { ReviewConnectionState, ReviewWords } from "../../state/review";
import { Icon } from "../primitives/Icon";

const CHECKING = "Checking the code host login…";
const SIGNED_IN = "Signed in";
const SIGNED_IN_AS = "Signed in as";
const WAITING_BROWSER = "Waiting for the browser…";
const WAITING_CODE = "Paste this code on";
const OPEN = "Open";
const CONTINUE = "Continue";
const CANCEL = "Cancel";
const COPY = "Copy code";
const READ_ONLY = "This browser can read the review but not change the code host login.";
const KEYRING = "Token in the system keyring";
const CONFIG_FOLDER = "Token in the config folder";

function placeLabel(place: "keyring" | "config_folder"): string {
  return place === "keyring" ? KEYRING : CONFIG_FOLDER;
}

function WaitingCode({
  login,
  hostLabel,
  canWrite,
  onOpen,
  onCopy,
  onCancel,
}: {
  login: Extract<LoginState, { login: "waiting_for_code" }>;
  hostLabel: string;
  canWrite: boolean;
  onOpen: (page: string) => void;
  onCopy: (code: string) => void;
  onCancel: () => void;
}) {
  return (
    <div className="review-signin-wait">
      <p className="detail">{`${WAITING_CODE} ${hostLabel}`}</p>
      <button className="review-code" type="button" onClick={() => onCopy(login.user_code)} title={COPY}>
        <span>{login.user_code}</span>
        <Icon name="copy-01" size="sm" tone="muted" />
      </button>
      <div className="review-signin-actions">
        <button className="button primary" type="button" onClick={() => onOpen(login.page)}>
          {`${OPEN} ${hostLabel}`}
        </button>
        {canWrite && (
          <button className="button" type="button" onClick={onCancel}>
            {CANCEL}
          </button>
        )}
      </div>
    </div>
  );
}

function WaitingBrowser({
  page,
  hostLabel,
  canWrite,
  onOpen,
  onCancel,
}: {
  page: string;
  hostLabel: string;
  canWrite: boolean;
  onOpen: (page: string) => void;
  onCancel: () => void;
}) {
  return (
    <div className="review-signin-wait">
      <p className="detail">{WAITING_BROWSER}</p>
      <div className="review-signin-actions">
        <button className="button primary" type="button" onClick={() => onOpen(page)}>
          {`${OPEN} ${hostLabel}`}
        </button>
        {canWrite && (
          <button className="button" type="button" onClick={onCancel}>
            {CANCEL}
          </button>
        )}
      </div>
    </div>
  );
}

export function ReviewSignIn({
  hostLabel,
  words,
  connection,
  login,
  canWrite,
  onSignIn,
  onRetry,
  onCancel,
  onOpen,
  onCopy,
  onSignOut,
}: {
  hostLabel: string;
  words: ReviewWords;
  connection: ReviewConnectionState;
  login: LoginState | undefined;
  canWrite: boolean;
  onSignIn: () => void;
  onRetry: () => void;
  onCancel: () => void;
  onOpen: (page: string) => void;
  onCopy: (code: string) => void;
  onSignOut: () => void;
}) {
  const failed = connection.state === "failed";
  const signedIn = login?.login === "signed_in";
  const title = failed ? words.unavailable : signedIn ? SIGNED_IN : words.signIn;
  const detail = failed ? connection.message : connection.state === "signed_out" ? connection.reason : "";
  return (
    <div className="review-signin">
      <div className="review-signin-card">
        <span className="review-signin-mark">
          <Icon name="git-pull-request" size="md" tone="muted" />
        </span>
        <h2>{title}</h2>
        {detail !== "" && <p className="detail">{detail}</p>}
        {login?.login === "checking" && <p className="detail">{CHECKING}</p>}
        {signedIn && (
          <p className="detail">
            {login.username ? `${SIGNED_IN_AS} @${login.username}` : SIGNED_IN}
            {` · ${placeLabel(login.place)}`}
          </p>
        )}
        {login?.login === "waiting_for_code" && (
          <WaitingCode
            login={login}
            hostLabel={hostLabel}
            canWrite={canWrite}
            onOpen={onOpen}
            onCopy={onCopy}
            onCancel={onCancel}
          />
        )}
        {login?.login === "waiting_for_browser" && (
          <WaitingBrowser
            page={login.page}
            hostLabel={hostLabel}
            canWrite={canWrite}
            onOpen={onOpen}
            onCancel={onCancel}
          />
        )}
        {login?.login !== "waiting_for_code" && login?.login !== "waiting_for_browser" && (
          <div className="review-signin-actions">
            {canWrite ? (
              <>
                <button className="button primary" type="button" onClick={signedIn ? onRetry : onSignIn}>
                  {signedIn ? CONTINUE : words.signIn}
                </button>
                {signedIn && (
                  <button className="button" type="button" onClick={onSignOut}>
                    Disconnect
                  </button>
                )}
              </>
            ) : (
              <p className="detail">{READ_ONLY}</p>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
