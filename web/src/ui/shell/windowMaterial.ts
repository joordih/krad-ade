import type { AppearanceMode } from "../../protocol/AppearanceMode";
import type { Hue } from "../../protocol/Hue";
import type { WindowMaterial } from "../../protocol/WindowMaterial";
import type { WindowTint } from "../../protocol/WindowTint";

export type WindowSurface = {
  materialClass: string;
  alpha: number;
  hue: Hue | null;
  hueToken: string | null;
};

export const HUE_TOKENS: Record<Hue, string> = {
  blue: "var(--krad-web-hue-blue)",
  purple: "var(--krad-web-hue-purple)",
  pink: "var(--krad-web-hue-pink)",
  red: "var(--krad-web-hue-red)",
  orange: "var(--krad-web-hue-orange)",
  yellow: "var(--krad-web-hue-yellow)",
  green: "var(--krad-web-hue-green)",
  teal: "var(--krad-web-hue-teal)",
  gray: "var(--krad-text-muted)",
};

const OPAQUE_ALPHA = 1;
const BLURRED_ALPHA = 0.85;
const MICA_LIGHT_ALPHA = 0.8;
const MICA_DARK_ALPHA = 0;
const GLASS_LIGHT_ALPHA = 0.8;
const GLASS_DARK_ALPHA = 0.65;
const TINT_MAX = 100;
const TINT_MIN = 0;

const TINT_ADJUSTABLE: ReadonlySet<WindowMaterial> = new Set(["Blurred", "Glass"]);

export function isDarkAppearance(appearance: AppearanceMode, systemDark: boolean): boolean {
  if (appearance === "Dark") return true;
  if (appearance === "Light") return false;
  return systemDark;
}

export function tintAdjustable(material: WindowMaterial): boolean {
  return TINT_ADJUSTABLE.has(material);
}

export function shellAlpha(material: WindowMaterial, dark: boolean): number {
  switch (material) {
    case "Opaque":
      return OPAQUE_ALPHA;
    case "Blurred":
      return BLURRED_ALPHA;
    case "Mica":
      return dark ? MICA_DARK_ALPHA : MICA_LIGHT_ALPHA;
    case "Glass":
      return dark ? GLASS_DARK_ALPHA : GLASS_LIGHT_ALPHA;
  }
}

export function tintAlpha(opacity: number | null | undefined): number | null {
  if (opacity === null || opacity === undefined || !Number.isFinite(opacity)) return null;
  const clamped = Math.min(TINT_MAX, Math.max(TINT_MIN, opacity));
  return clamped / TINT_MAX;
}

export function windowSurface(
  material: WindowMaterial,
  tint: WindowTint | null | undefined,
  appearance: AppearanceMode,
  systemDark: boolean,
): WindowSurface {
  const dark = isDarkAppearance(appearance, systemDark);
  const adjustable = tintAdjustable(material);
  const hue = adjustable ? (tint?.hue ?? null) : null;
  const alpha = (adjustable ? tintAlpha(tint?.opacity) : null) ?? shellAlpha(material, dark);
  return {
    materialClass: `backdrop-material-${material.toLowerCase()}`,
    alpha,
    hue,
    hueToken: hue ? HUE_TOKENS[hue] : null,
  };
}
