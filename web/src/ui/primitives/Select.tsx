import type { SelectHTMLAttributes } from "react";
import { Icon } from "./Icon";

export function Select({ className, ...props }: SelectHTMLAttributes<HTMLSelectElement>) {
  const field = className ? `select-field ${className}` : "select-field";
  return (
    <span className="select-wrap">
      <select className={field} {...props} />
      <Icon name="arrow-down-01" size="xs" tone="muted" />
    </span>
  );
}
