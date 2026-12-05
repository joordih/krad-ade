import { useEffect, useState } from "react";
import type { WinnerOutcome } from "../../protocol/WinnerOutcome";
import {
  checkVariantWorktreesCommand,
  pickVariantCommand,
  retestVariantCommand,
} from "../../state/commands/variants";
import { chatHarnesses, defaultChatHarness, detectedAgents, isChatHarness, isOffered } from "../../state/harnesses";
import { groupsOf } from "../../state/sessions";
import { AppStore, LOCAL, type AppState } from "../../state/store";
import { pushToast } from "../../state/toasts";
import {
  CANCEL_LABEL,
  CONFIRM_LABEL,
  DISCARD_SUFFIX,
  NEW_RUN_LABEL,
  NO_AGENTS_TEXT,
  NO_GROUP_TEXT,
  NO_RUNS_TEXT,
  PICK_PREFIX,
  RUN_PREFIX,
  VIEW_TITLE,
  outcomeLabel,
  runForActiveGroup,
  runSubtitle,
  runTotals,
  runsForGroup,
  totalsText,
  variantLabel,
  nowSeconds,
  type VariantSettings,
} from "../../state/variants";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { VariantColumn } from "./VariantColumn";
import { VariantDraft } from "./VariantDraft";

type Confirm = { variant: number; outcome: WinnerOutcome };

type Props = {
  store: AppStore;
  state: AppState;
  environment: string;
  group: number | undefined;
  canDrive: boolean;
  onOpenTerminal: (terminal: number) => void;
};

export function VariantsView({ store, state, environment, group, canDrive, onOpenTerminal }: Props) {
  const [now, setNow] = useState(nowSeconds);
  const [chosenRun, setChosenRun] = useState<number>();
  const [confirm, setConfirm] = useState<Confirm>();
  const [draft, setDraft] = useState(false);

  const runs = state.views[LOCAL]?.environments.find((known) => known.name === environment)?.variant_runs?.runs ?? [];
  const active = group === undefined ? undefined : runForActiveGroup(runs, group);
  const tabs = active ? runsForGroup(runs, active.group) : [];
  const shown = tabs.find((known) => known.id === chosenRun) ?? tabs[0];
  const totals = shown ? runTotals(shown, now) : undefined;
  const effectiveGroup = active?.group ?? group;
  const groups = groupsOf(state, environment);
  const activeGroup = groups.find((known) => known.group?.id === effectiveGroup)?.group;
  const settings = state.views[LOCAL]?.snapshot?.settings;
  const hosts = state.views[LOCAL]?.snapshot?.hosts;
  const environmentData = state.views[LOCAL]?.environments.find((known) => known.name === environment);
  const detected = detectedAgents(hosts, environment, environmentData?.host);
  const harnesses = chatHarnesses(settings).filter(
    (harness) => detected.includes(harness) && isChatHarness(harness) && isOffered(harness, detected, settings?.offered_twin),
  );
  const preferred = defaultChatHarness(settings);
  const draftHarnesses =
    harnesses.includes(preferred) ? [preferred, ...harnesses.filter((harness) => harness !== preferred)] : harnesses;
  const confirmVariant = shown?.variants.find((known) => known.id === confirm?.variant);

  useEffect(() => {
    const tick = window.setInterval(() => setNow(nowSeconds()), 1000);
    return () => window.clearInterval(tick);
  }, []);

  useEffect(() => {
    setChosenRun(undefined);
    setConfirm(undefined);
    setDraft(false);
  }, [environment, group]);

  useEffect(() => {
    if (group === undefined) return;
    void store.send(LOCAL, checkVariantWorktreesCommand(environment)).catch(() => undefined);
  }, [store, environment, group]);

  function openDraft() {
    if (group === undefined) {
      pushToast({ level: "warning", text: NO_GROUP_TEXT });
      return;
    }
    if (harnesses.length === 0) {
      pushToast({ level: "warning", text: NO_AGENTS_TEXT });
      return;
    }
    setDraft(true);
  }

  function retest(variant: number) {
    if (!shown) return;
    sendCommand(store, LOCAL, retestVariantCommand(environment, shown.id, variant));
  }

  function pick(variant: number) {
    setConfirm({ variant, outcome: "keep_worktree" });
  }

  function win() {
    if (!shown || !confirm) return;
    sendCommand(store, LOCAL, pickVariantCommand(environment, shown.id, confirm.variant, confirm.outcome));
    setConfirm(undefined);
  }

  return (
    <main className="main variants-main">
      <header className="variants-head">
        <div className="variants-head-text">
          <h2>{VIEW_TITLE}</h2>
          {shown ? <p className="variants-subtitle">{runSubtitle(shown)}</p> : null}
        </div>
      </header>
      {group === undefined ? (
        <p className="variants-empty">{NO_GROUP_TEXT}</p>
      ) : (
        <>
          {tabs.length > 1 ? (
            <nav className="variants-tabs" aria-label="Variant runs">
              {tabs.map((known) => (
                <button
                  className={`variants-tab ${shown?.id === known.id ? "active" : ""}`}
                  key={known.id}
                  onClick={() => {
                    setChosenRun(known.id);
                    setConfirm(undefined);
                  }}
                >
                  {RUN_PREFIX}
                  {known.id}
                </button>
              ))}
            </nav>
          ) : null}
          <div className="variants-body">
            {shown && totals ? (
              <div className="variants-columns">
                {shown.variants.map((variant) => (
                  <VariantColumn
                    key={variant.id}
                    run={shown}
                    variant={variant}
                    totals={totals}
                    now={now}
                    settings={(settings ?? {}) as VariantSettings}
                    canDrive={canDrive}
                    onOpen={onOpenTerminal}
                    onRetest={retest}
                    onPick={pick}
                  />
                ))}
              </div>
            ) : (
              <p className="variants-empty">{NO_RUNS_TEXT}</p>
            )}
          </div>
        </>
      )}
      <footer className="variants-foot">
        {confirm && confirmVariant && shown ? (
          <div className="variants-pick">
            <p className="variants-question">
              {PICK_PREFIX}
              {variantLabel(confirmVariant, settings ?? {})}
              {DISCARD_SUFFIX}
            </p>
            <div className="variants-outcomes">
              {(["keep_worktree", "apply_onto_base"] as const).map((outcome) => (
                <button
                  className={`variants-outcome ${confirm.outcome === outcome ? "active" : ""}`}
                  key={outcome}
                  onClick={() => setConfirm({ ...confirm, outcome })}
                >
                  {outcomeLabel(outcome)}
                </button>
              ))}
            </div>
            <span className="variants-spacer" />
            <button className="button" onClick={() => setConfirm(undefined)}>
              {CANCEL_LABEL}
            </button>
            <button className="button variants-danger" onClick={win}>
              <Icon name="crown" size="sm" />
              {CONFIRM_LABEL}
            </button>
          </div>
        ) : (
          <div className="variants-summary">
            {totals ? <span className="variants-totals">{totalsText(totals)}</span> : null}
            <span className="variants-spacer" />
            {canDrive ? (
              <button className="button variants-new" onClick={openDraft}>
                <Icon name="workflow-square-10" size="sm" />
                {NEW_RUN_LABEL}
              </button>
            ) : null}
          </div>
        )}
      </footer>
      {draft && effectiveGroup !== undefined ? (
        <VariantDraft
          store={store}
          environment={environment}
          group={effectiveGroup}
          root={activeGroup?.root ?? ""}
          harnesses={draftHarnesses}
          settings={settings}
          onClose={() => setDraft(false)}
          onLaunched={() => setChosenRun(undefined)}
        />
      ) : null}
    </main>
  );
}
