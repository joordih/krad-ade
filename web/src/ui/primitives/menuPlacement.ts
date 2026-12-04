export type Placement = "below-end" | "below-start" | "above-start" | "above-end" | "under-tabs";

export type AnchorRect = {
  top: number;
  left: number;
  width: number;
  height: number;
};

export type MenuSize = {
  width: number;
  height: number;
};

export type Viewport = {
  width: number;
  height: number;
};

export type PopoverPosition = {
  top: number;
  left: number;
  maxHeight: number;
};

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), Math.max(min, max));
}

export function placePopover(
  anchor: AnchorRect,
  menu: MenuSize,
  viewport: Viewport,
  placement: Placement,
  gap: number,
  margin: number,
): PopoverPosition {
  const height = Math.min(Math.max(menu.height, 0), Math.max(0, viewport.height - margin * 2));
  const belowTop = anchor.top + anchor.height + gap;
  const aboveTop = anchor.top - gap - height;
  const belowSpace = viewport.height - margin - belowTop;
  const aboveSpace = anchor.top - gap - margin;
  const prefersAbove = placement === "above-start" || placement === "above-end";
  let top = prefersAbove ? aboveTop : belowTop;
  if (prefersAbove && aboveSpace < height && belowSpace > aboveSpace) top = belowTop;
  if (!prefersAbove && belowSpace < height && aboveSpace > belowSpace) top = aboveTop;
  const clampedTop = clamp(top, margin, viewport.height - margin - height);
  const alignEnd = placement === "below-end" || placement === "above-end";
  const left = alignEnd ? anchor.left + anchor.width - menu.width : anchor.left;
  const clampedLeft = clamp(left, margin, viewport.width - menu.width - margin);
  const maxHeight = Math.max(0, Math.min(height, viewport.height - clampedTop - margin));
  return { top: clampedTop, left: clampedLeft, maxHeight };
}
