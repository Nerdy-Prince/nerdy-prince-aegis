import type { ReactNode } from "react";

export type BadgeTone = "ok" | "warn" | "alert" | "muted" | "info";

export interface BadgeProps {
  tone?: BadgeTone;
  children: ReactNode;
  className?: string;
  title?: string;
}

/** Small status chip. Cyan (`ok`) is reserved for confirmed safety. */
export function Badge({ tone = "muted", children, className, title }: BadgeProps) {
  return (
    <span className={["badge", `badge--${tone}`, className].filter(Boolean).join(" ")} title={title}>
      <span className="badge__dot" aria-hidden="true" />
      <span className="badge__text">{children}</span>
    </span>
  );
}
