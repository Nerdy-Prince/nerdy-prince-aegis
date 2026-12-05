import type { ButtonHTMLAttributes, ReactNode } from "react";

import { playClick } from "../lib/sound";
import { useUiStore } from "../store/useUiStore";
import { Icon, type IconName } from "./Icon";

export type ButtonVariant = "primary" | "ghost" | "quiet" | "danger";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: "sm" | "md" | "lg";
  icon?: IconName;
  iconRight?: IconName;
  busy?: boolean;
  children?: ReactNode;
}

export function Button({
  variant = "ghost",
  size = "md",
  icon,
  iconRight,
  busy = false,
  className,
  children,
  onClick,
  disabled,
  type = "button",
  ...rest
}: ButtonProps) {
  const classes = ["btn", `btn--${variant}`, `btn--${size}`, className].filter(Boolean).join(" ");

  return (
    <button
      type={type}
      className={classes}
      disabled={disabled || busy}
      aria-busy={busy || undefined}
      onClick={(event) => {
        if (useUiStore.getState().sound) playClick(true);
        onClick?.(event);
      }}
      {...rest}
    >
      <span className="btn__sheen" aria-hidden="true" />
      {busy ? <span className="btn__spinner" aria-hidden="true" /> : icon ? <Icon name={icon} size={15} /> : null}
      {children ? <span className="btn__label">{children}</span> : null}
      {iconRight && !busy ? <Icon name={iconRight} size={14} className="btn__icon-right" /> : null}
    </button>
  );
}
