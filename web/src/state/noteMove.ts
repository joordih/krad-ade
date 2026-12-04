export function toggleChecked(checked: ReadonlySet<string>, path: string): Set<string> {
  const next = new Set(checked);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  return next;
}

export function movablePaths(paths: readonly string[], into: string): string[] {
  const blocked = paths.filter((path) => path === into || into.startsWith(`${path}/`));
  const seen = new Set<string>();
  const result: string[] = [];
  for (const path of paths) {
    if (path === "" || seen.has(path)) continue;
    seen.add(path);
    if (blocked.some((root) => path === root || path.startsWith(`${root}/`))) continue;
    result.push(path);
  }
  return result;
}
