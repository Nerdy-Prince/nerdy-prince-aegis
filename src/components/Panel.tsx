import type { ReactNode } from "react";

export interface PanelProps {
  eyebrow?: ReactNode;
  title?: ReactNode;
  actions?: ReactNode;
  tone?: "default" | "verified" | "alert" | "quiet";
  ornate?: boolean;
  className?: string;
  bodyClassName?: string;
  footer?: ReactNode;
  children: ReactNode;
}

export function Panel({
  eyebrow,
  title,
  actions,
  tone = "default",
  ornate = false,
  className,
  bodyClassName,
  footer,
  children,
}: PanelProps) {
  const classes = ["panel", `panel--${tone}`, ornate ? "panel--ornate" : "", className].filter(Boolean).join(" ");

  return (
    <section className={classes}>
      <span className="panel__corner panel__corner--tl" aria-hidden="true" />
      <span className="panel__corner panel__corner--tr" aria-hidden="true" />
      <span className="panel__corner panel__corner--bl" aria-hidden="true" />
      <span className="panel__corner panel__corner--br" aria-hidden="true" />
      {(eyebrow || title || actions) && (
        <header className="panel__head">
          <div className="panel__title-group">
            {eyebrow ? <span className="eyebrow">{eyebrow}</span> : null}
            {title ? <h2 className="panel__title">{title}</h2> : null}
          </div>
          {actions ? <div className="panel__actions">{actions}</div> : null}
        </header>
      )}
      <div className={["panel__body", bodyClassName].filter(Boolean).join(" ")}>{children}</div>
      {footer ? <footer className="panel__foot">{footer}</footer> : null}
    </section>
  );
}
