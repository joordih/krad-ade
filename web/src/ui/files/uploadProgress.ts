export type UploadState = {
  items: number;
  done: number;
  name: string;
  sent: number;
  total: number;
};

const FULL_PERCENT = 100;
const MIN_PERCENT = 0;

export function uploadPercent(sent: number, total: number): number {
  if (total <= 0) return MIN_PERCENT;
  const percent = Math.round((Math.max(sent, 0) / total) * FULL_PERCENT);
  return Math.max(MIN_PERCENT, Math.min(FULL_PERCENT, percent));
}

export function uploadLabel(state: UploadState): string {
  const count = state.items > 1 ? `${Math.min(state.done + 1, state.items)} of ${state.items}` : state.name;
  if (state.total <= 0) return `Uploading ${count}`;
  return `Uploading ${count} · ${uploadPercent(state.sent, state.total)}%`;
}
