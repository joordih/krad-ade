import { useEffect, useState } from "react";
import { clampSidebarWidth, readSidebarWidth, writeSidebarWidth } from "../../state/shellPrefs";

export function useSidebarWidth() {
  const [wanted, setWanted] = useState(() => readSidebarWidth(window.innerWidth));
  const [available, setAvailable] = useState(() => window.innerWidth);

  useEffect(() => {
    const measure = () => setAvailable(window.innerWidth);
    addEventListener("resize", measure);
    return () => removeEventListener("resize", measure);
  }, []);

  return {
    width: clampSidebarWidth(wanted, available),
    resize: setWanted,
    settle: (next: number) => {
      const kept = clampSidebarWidth(next, available);
      setWanted(kept);
      writeSidebarWidth(kept);
    },
  };
}
