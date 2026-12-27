import type { SessionItem } from "./sessions";
import { workersOf } from "./workers";

export type Twig = {
  worker: boolean;
  nextSession: boolean;
  nextWorker: boolean;
};

export type SessionTreeRow = { item: SessionItem; twig: Twig };

function keyOf(item: SessionItem, session: number = item.session.id): string {
  return `${item.runtime}/${item.environment}/${session}`;
}

export function twigOf(workers: readonly boolean[], index: number): Twig {
  return {
    worker: workers[index] ?? false,
    nextSession: workers.slice(index + 1).includes(false),
    nextWorker: workers[index + 1] ?? false,
  };
}

export function sessionTree(items: readonly SessionItem[]): SessionTreeRow[] {
  const known = new Map(items.map((item) => [keyOf(item), item]));
  const led = new Set<string>();
  const workersIn = (item: SessionItem) =>
    workersOf(item.session).flatMap((worker) => {
      const found = worker.session == null ? undefined : known.get(keyOf(item, worker.session));
      return found && found !== item ? [found] : [];
    });
  for (const item of items) for (const worker of workersIn(item)) led.add(keyOf(worker));

  const placed = new Set<string>();
  const ordered: { item: SessionItem; worker: boolean }[] = [];
  const place = (item: SessionItem, worker: boolean) => {
    if (placed.has(keyOf(item))) return;
    placed.add(keyOf(item));
    ordered.push({ item, worker });
    for (const next of workersIn(item)) place(next, true);
  };
  for (const item of items) if (!led.has(keyOf(item))) place(item, false);
  for (const item of items) place(item, false);

  const workers = ordered.map((row) => row.worker);
  return ordered.map(({ item }, index) => ({ item, twig: twigOf(workers, index) }));
}
