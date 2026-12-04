import { Fragment } from "react";
import type { UsageBlock } from "../../state/usage";
import {
  activeHost,
  usageBarShown,
  usageBlocks,
  usageHarnesses,
  type Usage,
} from "../../state/usage";
import { harnessIcon, harnessTone } from "../../state/harnesses";
import type { Settings } from "../../protocol/Settings";
import type { RuntimeView } from "../../state/runtimeView";
import type { AppStore } from "../../state/store";
import { LOCAL } from "../../state/store";
import { usagePlaceCommand, usageRefreshCommand } from "../../state/commands/usage";
import { Icon } from "../primitives/Icon";
import { sendCommand } from "../primitives/send";
import { useNow } from "./useNow";
import { useUsagePlacement } from "./useUsagePlacement";

const BAR_LABEL = "Plan usage";
const REFRESH_TITLE = "Refresh usage";
const BLOCK_SEPARATOR = "·";

type Props = {
  store: AppStore;
  view: RuntimeView | undefined;
  environment: string | undefined;
};

function Meter({ block }: { block: UsageBlock }) {
  return (
    <span className={`usage-meter${block.stale ? " stale" : ""} tone-${block.meter.tone}`}>
      <span className="usage-meter-fill" style={{ width: `${block.meter.used}%` }} />
    </span>
  );
}

function Cells({ block }: { block: UsageBlock }) {
  return block.cells.map((cell, index) => (
    <Fragment key={`${index}-${cell.text}`}>
      {index > 0 && <span className="usage-separator">{BLOCK_SEPARATOR}</span>}
      <span className={`usage-cell${block.stale ? " stale" : ""} tone-${cell.tone}`}>{cell.text}</span>
    </Fragment>
  ));
}

function Block({ block }: { block: UsageBlock }) {
  return (
    <div className="usage-block" title={block.tooltip}>
      <Icon name={harnessIcon(block.harness)} size="xs" tone={harnessTone(block.harness)} />
      <Meter block={block} />
      {block.status ? <span className="usage-status">{block.status}</span> : <Cells block={block} />}
    </div>
  );
}

function harnessList(view: RuntimeView | undefined, environment: string | undefined, host: ReturnType<typeof activeHost>, usage: Usage) {
  return usageHarnesses(view?.snapshot?.hosts, environment ?? "", host, usage);
}

function blockList(
  view: RuntimeView | undefined,
  environment: string | undefined,
  settings: Settings | undefined,
  now: number,
) {
  const usage = view?.usage ?? [];
  const host = activeHost(view?.environments ?? [], environment);
  const harnesses = harnessList(view, environment, host, usage);
  return usageBlocks(usage, harnesses, host, settings, now);
}

export function UsageBar({ store, view, environment }: Props) {
  const settings = view?.snapshot?.settings;
  const shown = usageBarShown(settings);
  const now = useNow();
  const blocks = blockList(view, environment, settings, now);
  useUsagePlacement(store, LOCAL, shown, environment);
  if (!shown || blocks.length === 0) return null;
  function refresh() {
    sendCommand(store, LOCAL, usagePlaceCommand(environment ? { environment, root: null } : null));
    sendCommand(store, LOCAL, usageRefreshCommand());
  }
  return (
    <section className="usage-bar" aria-label={BAR_LABEL}>
      <div className="usage-bar-blocks">
        {blocks.map((block) => (
          <Block key={block.harness} block={block} />
        ))}
      </div>
      <button className="usage-refresh" type="button" title={REFRESH_TITLE} aria-label={REFRESH_TITLE} onClick={refresh}>
        <Icon name="refresh" size="sm" tone="muted" />
      </button>
    </section>
  );
}
