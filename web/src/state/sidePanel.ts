export const SIDE_PANEL_SECTIONS = ["explorer", "changes", "search", "problems"] as const;

export type SidePanelSection = (typeof SIDE_PANEL_SECTIONS)[number];

export const SIDE_PANEL_EVENT = "krad-web:open-side-panel";

export type SidePanelRequest = { section: SidePanelSection };

export function isSidePanelSection(value: unknown): value is SidePanelSection {
  return SIDE_PANEL_SECTIONS.some((section) => section === value);
}

export function sidePanelRequest(event: Event): SidePanelSection | undefined {
  const detail = (event as CustomEvent<unknown>).detail;
  if (!detail || typeof detail !== "object") return undefined;
  const section = (detail as { section?: unknown }).section;
  return isSidePanelSection(section) ? section : undefined;
}

export function openSidePanel(section: SidePanelSection): void {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent<SidePanelRequest>(SIDE_PANEL_EVENT, { detail: { section } }));
}
