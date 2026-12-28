import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Glyph, type GlyphName } from "./Glyph";
import { Icon } from "./Icon";
import { placePopover, type Placement } from "./menuPlacement";

export type { Placement } from "./menuPlacement";

const CLOSE_LABEL = "Close";
const MENU_GAP_TOKEN = "--krad-web-menu-gap";
const MENU_EDGE_TOKEN = "--krad-web-menu-edge";

type Box = {
  top: number;
  left: number;
  maxHeight: number;
  width: number;
};

function tokenPx(name: string): number {
  const parsed = Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue(name));
  return Number.isFinite(parsed) ? parsed : 0;
}

function anchorRectFor(anchor: HTMLElement | null, placement: Placement): DOMRect | null {
  const host = anchor?.parentElement;
  if (!host) return null;
  if (placement === "under-tabs") {
    const tabs = host.querySelector(".tabs") ?? document.querySelector(".tabs");
    if (tabs) return tabs.getBoundingClientRect();
  }
  return host.getBoundingClientRect();
}

export function useMenu() {
  const [open, setOpen] = useState(false);
  return { open, show: () => setOpen(true), close: () => setOpen(false) };
}

export function MenuTrigger({
  title,
  onClick,
  className = "row-more",
  icon = "more-horizontal",
}: {
  title: string;
  onClick: () => void;
  className?: string;
  icon?: string;
}) {
  return (
    <button
      className={`round ${className}`}
      title={title}
      aria-label={title}
      aria-haspopup="menu"
      onClick={(event) => {
        event.stopPropagation();
        onClick();
      }}
    >
      <Icon name={icon} size="sm" />
    </button>
  );
}

export function Floating({
  title,
  wide,
  onClose,
  placement = "below-end",
  className,
  children,
}: {
  title: string;
  wide: boolean;
  onClose: () => void;
  placement?: Placement;
  className?: string;
  bare?: boolean;
  children: ReactNode;
}) {
  const anchor = useRef<HTMLSpanElement | null>(null);
  const surface = useRef<HTMLDivElement | null>(null);
  const [box, setBox] = useState<Box>();
  const fill = className?.split(" ").includes("fill") ?? false;

  useLayoutEffect(() => {
    if (!wide) {
      setBox(undefined);
      return;
    }
    const place = () => {
      const rect = anchorRectFor(anchor.current, placement);
      const menu = surface.current;
      if (!rect || !menu) return;
      const width = fill ? rect.width : menu.offsetWidth;
      const spot = placePopover(
        rect,
        { width, height: menu.offsetHeight },
        { width: window.innerWidth, height: window.innerHeight },
        placement,
        tokenPx(MENU_GAP_TOKEN),
        tokenPx(MENU_EDGE_TOKEN),
      );
      setBox({ ...spot, width });
    };
    place();
    window.addEventListener("resize", place);
    window.addEventListener("scroll", place, true);
    return () => {
      window.removeEventListener("resize", place);
      window.removeEventListener("scroll", place, true);
    };
  }, [wide, placement, fill]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const shape = wide ? `menu popover ${placement}` : "menu sheet";
  const style: CSSProperties | undefined =
    wide && box
      ? {
          top: box.top,
          left: box.left,
          maxHeight: box.maxHeight,
          width: fill ? box.width : undefined,
        }
      : undefined;

  return (
    <>
      <span ref={anchor} className="menu-anchor" aria-hidden="true" />
      {createPortal(<button className="menu-scrim" aria-label={CLOSE_LABEL} onClick={onClose} />, document.body)}
      {createPortal(
        <div
          ref={surface}
          className={className ? `${shape} ${className}` : shape}
          style={style}
          role="menu"
          aria-label={title}
        >
          {!wide && (
            <div className="menu-head">
              <span className="menu-title">{title}</span>
              <button className="round menu-close" title={CLOSE_LABEL} aria-label={CLOSE_LABEL} onClick={onClose}>
                <Icon name="cancel-01" size="sm" />
              </button>
            </div>
          )}
          {children}
        </div>,
        document.body,
      )}
    </>
  );
}

export function MenuSurface({
  title,
  wide,
  onClose,
  placement,
  className,
  children,
}: {
  title: string;
  wide: boolean;
  onClose: () => void;
  placement?: Placement;
  className?: string;
  children: (dismiss: () => void) => ReactNode;
}) {
  return (
    <Floating title={title} wide={wide} onClose={onClose} placement={placement} className={className}>
      <div className="menu-list">{children(onClose)}</div>
    </Floating>
  );
}

export function MenuItem({
  label,
  detail,
  hint,
  icon,
  glyph,
  danger = false,
  disabled = false,
  checked,
  toggle = false,
  onPick,
}: {
  label: string;
  detail?: string;
  hint?: string;
  icon?: string;
  glyph?: GlyphName;
  danger?: boolean;
  disabled?: boolean;
  checked?: boolean;
  toggle?: boolean;
  onPick: () => void;
}) {
  const classes = ["menu-item"];
  if (danger) classes.push("danger");
  if (checked && !toggle) classes.push("checked");
  const choice = toggle ? "menuitemcheckbox" : "menuitemradio";
  return (
    <button
      className={classes.join(" ")}
      role={checked === undefined ? "menuitem" : choice}
      aria-checked={checked}
      disabled={disabled}
      onClick={onPick}
    >
      {glyph && <Glyph name={glyph} />}
      {icon && <Icon name={icon} size="sm" />}
      <span className="menu-item-text">
        <span>{label}</span>
        {detail && <span className="detail">{detail}</span>}
      </span>
      {hint && <span className="menu-hint">{hint}</span>}
      {checked && <Glyph name="check" />}
    </button>
  );
}

export function MenuSection({ children }: { children: ReactNode }) {
  return <div className="menu-section">{children}</div>;
}

export function MenuSeparator() {
  return <div className="menu-separator" role="separator" />;
}
