import type { Variant } from "../../protocol/Variant";
import type { VariantRun } from "../../protocol/VariantRun";
import { harnessIcon, harnessTone } from "../../state/harnesses";
import {
  CHEAPEST_LABEL,
  FASTEST_LABEL,
  IN_SEPARATOR,
  NO_TESTS_TEXT,
  OPEN_LABEL,
  PICK_LABEL,
  RUNNING_FOR,
  TEST_LABEL,
  TOOK,
  canWin,
  diffFacts,
  durationText,
  elapsedSeconds,
  isClosed,
  spendFacts,
  statusLabel,
  statusTone,
  taskText,
  variantLabel,
  verdictLabel,
  type RunTotals,
  type VariantSettings,
} from "../../state/variants";
import { Icon } from "../primitives/Icon";

type Props = {
  run: VariantRun;
  variant: Variant;
  totals: RunTotals;
  now: number;
  settings: VariantSettings;
  canDrive: boolean;
  onOpen: (terminal: number) => void;
  onRetest: (variant: number) => void;
  onPick: (variant: number) => void;
};

export function VariantColumn({ run, variant, totals, now, settings, canDrive, onOpen, onRetest, onPick }: Props) {
  const elapsed = elapsedSeconds(variant, now);
  const diff = diffFacts(variant.diff);
  const test = variant.test;
  const testTone = test ? (test.verdict === "passed" ? "success" : "error") : "muted";
  const openable = variant.terminal !== null && variant.terminal !== undefined;
  const win = canWin(variant) && !run.decision;

  return (
    <article className="variants-column">
      <header className="variants-column-head">
        <Icon name={harnessIcon(variant.spec.harness)} tone={harnessTone(variant.spec.harness)} size="sm" />
        <span className="variants-column-name">{variantLabel(variant, settings)}</span>
      </header>
      <span className={`variants-status ${statusTone(variant)}`}>{statusLabel(variant)}</span>
      {totals.cheapest === variant.id || totals.fastest === variant.id ? (
        <span className="variants-badges">
          {[totals.cheapest === variant.id ? CHEAPEST_LABEL : "", totals.fastest === variant.id ? FASTEST_LABEL : ""]
            .filter(Boolean)
            .join(" · ")}
        </span>
      ) : null}
      <span className="variants-fact">{spendFacts(variant.spent)}</span>
      {elapsed === undefined ? null : (
        <span className="variants-fact muted">
          {variant.finished_at ? TOOK : RUNNING_FOR}
          {durationText(elapsed)}
        </span>
      )}
      {test ? (
        <span className={`variants-fact ${testTone}`}>
          {verdictLabel(test.verdict)}
          {IN_SEPARATOR}
          {durationText(test.took.secs)}
        </span>
      ) : run.test ? (
        <span className="variants-fact muted">{taskText(run.test)}</span>
      ) : (
        <span className="variants-fact muted">{NO_TESTS_TEXT}</span>
      )}
      <span className={`variants-fact ${variant.diff ? "" : "muted"}`}>{diff.head}</span>
      {diff.files.map((file) => (
        <span className="variants-diff-file" key={file}>
          {file}
        </span>
      ))}
      {diff.more ? <span className="variants-fact muted">{diff.more}</span> : null}
      {variant.spec.instruction ? <span className="variants-fact muted">{variant.spec.instruction}</span> : null}
      <div className="variants-actions">
        {openable && (!isClosed(variant) || variant.status === "chosen") ? (
          <button className="button variants-action" onClick={() => onOpen(variant.terminal as number)}>
            <Icon name="square-arrow-up-right" size="sm" />
            {OPEN_LABEL}
          </button>
        ) : null}
        {run.test && win && canDrive ? (
          <button className="button variants-action" onClick={() => onRetest(variant.id)}>
            <Icon name="play-circle" size="sm" />
            {TEST_LABEL}
          </button>
        ) : null}
        {win && canDrive ? (
          <button className="button primary variants-action" onClick={() => onPick(variant.id)}>
            <Icon name="crown" size="sm" />
            {PICK_LABEL}
          </button>
        ) : null}
      </div>
    </article>
  );
}

