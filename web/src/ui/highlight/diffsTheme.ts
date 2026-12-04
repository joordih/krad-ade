import { registerCustomTheme } from "@pierre/diffs";
import { useEffect, useState } from "react";
import type { ThemeRegistrationRaw } from "shiki/core";
import { useSyntaxTheme } from "./useSyntaxTheme";

const THEMES_KEY = "__kradDiffThemes";

function registered(): Set<string> {
  const scope = globalThis as typeof globalThis & { [THEMES_KEY]?: Set<string> };
  scope[THEMES_KEY] ??= new Set();
  return scope[THEMES_KEY];
}

export function registerDiffTheme(theme: ThemeRegistrationRaw, name: string): string {
  const names = registered();
  if (!names.has(name)) {
    registerCustomTheme(name, () => Promise.resolve(theme), "textmate");
    names.add(name);
  }
  return name;
}

export function useDiffTheme(): string | undefined {
  const theme = useSyntaxTheme();
  const [name, setName] = useState<string | undefined>(undefined);
  useEffect(() => {
    if (theme) setName(registerDiffTheme(theme, theme.name ?? "krad-editor"));
  }, [theme]);
  return name;
}
