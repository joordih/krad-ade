import { useEffect, useState, type CSSProperties } from "react";
import type { Settings } from "../../protocol/Settings";
import { windowSurface } from "./windowMaterial";

const DARK_QUERY = "(prefers-color-scheme: dark)";
const FALLBACK_TINT = "var(--krad-shell-ink)";

function prefersDark(): boolean {
  return typeof window.matchMedia === "function" && window.matchMedia(DARK_QUERY).matches;
}

export function Backdrop({ settings, image }: { settings?: Settings; image?: string }) {
  const [systemDark, setSystemDark] = useState(prefersDark);

  useEffect(() => {
    if (settings?.appearance !== "System") return;
    const media = window.matchMedia(DARK_QUERY);
    const update = () => setSystemDark(media.matches);
    update();
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [settings?.appearance]);

  if (!settings) {
    return (
      <div className="backdrop" aria-hidden="true">
        {image && <img className="backdrop-image" src={image} alt="" />}
        <div className="backdrop-veil" />
      </div>
    );
  }

  const surface = windowSurface(settings.window_material, settings.window_tint, settings.appearance, systemDark);
  const style = {
    "--krad-web-shell-alpha": surface.alpha,
    "--krad-web-tint-hue": surface.hueToken ?? FALLBACK_TINT,
  } as CSSProperties;

  return (
    <div className={`backdrop ${surface.materialClass}`} style={style} aria-hidden="true">
      {image && <img className="backdrop-image" src={image} alt="" />}
      <div className="backdrop-surface" />
      <div className="backdrop-veil" />
    </div>
  );
}
