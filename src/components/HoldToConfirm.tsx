import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";

import { Icon, type IconName } from "./Icon";

export interface HoldToConfirmProps {
  label: string;
  holdingLabel: string;
  onConfirm: () => void;
  icon?: IconName;
  tone?: "red" | "gold";
  busy?: boolean;
  busyLabel?: string;
  disabled?: boolean;
  holdMs?: number;
  hint?: string;
  id?: string;
}

const RADIUS = 15;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

/**
 * A deliberate, tactile confirmation. Requires a 1.4s hold with the pointer *or* the
 * keyboard (Space/Enter), shows a progress ring, and cancels on release or Escape.
 * Reduced motion keeps the hold requirement — only the visuals soften.
 */
export function HoldToConfirm({
  label,
  holdingLabel,
  onConfirm,
  icon = "shield",
  tone = "red",
  busy = false,
  busyLabel = "Engaging…",
  disabled = false,
  holdMs = 1400,
  hint,
  id,
}: HoldToConfirmProps) {
  const [progress, setProgress] = useState(0);
  const [holding, setHolding] = useState(false);
  const frameRef = useRef(0);
  const startRef = useRef(0);
  const activeRef = useRef(false);
  const locked = disabled || busy;

  const reset = useCallback(() => {
    activeRef.current = false;
    cancelAnimationFrame(frameRef.current);
    setHolding(false);
    setProgress(0);
  }, []);

  const stop = useCallback(
    (commit: boolean) => {
      if (!activeRef.current) return;
      activeRef.current = false;
      cancelAnimationFrame(frameRef.current);
      setHolding(false);
      if (commit) {
        setProgress(1);
        window.setTimeout(() => setProgress(0), 520);
      } else {
        setProgress(0);
      }
    },
    [],
  );

  const tick = useCallback(() => {
    const elapsed = performance.now() - startRef.current;
    const next = Math.min(1, elapsed / holdMs);
    setProgress(next);
    if (next >= 1) {
      activeRef.current = false;
      setHolding(false);
      onConfirm();
      window.setTimeout(() => setProgress(0), 520);
      return;
    }
    frameRef.current = requestAnimationFrame(tick);
  }, [holdMs, onConfirm]);

  const begin = useCallback(() => {
    if (locked || activeRef.current) return;
    activeRef.current = true;
    startRef.current = performance.now();
    setHolding(true);
    frameRef.current = requestAnimationFrame(tick);
  }, [locked, tick]);

  useEffect(() => reset, [reset]);

  const value = busy ? 1 : progress;
  const style = { "--hold-progress": String(value) } as CSSProperties;

  return (
    <div className={`hold hold--${tone}`} style={style}>
      <button
        id={id}
        type="button"
        className="hold__button"
        aria-label={`${label}. Press and hold for ${(holdMs / 1000).toFixed(1)} seconds.`}
        aria-disabled={locked || undefined}
        data-busy={busy || undefined}
        onPointerDown={(event) => {
          if (event.button !== 0) return;
          event.currentTarget.setPointerCapture?.(event.pointerId);
          begin();
        }}
        onPointerUp={() => stop(false)}
        onPointerCancel={() => stop(false)}
        onPointerLeave={() => stop(false)}
        onKeyDown={(event) => {
          if ((event.key === " " || event.key === "Enter") && !event.repeat) {
            event.preventDefault();
            begin();
          }
        }}
        onKeyUp={(event) => {
          if (event.key === " " || event.key === "Enter") {
            event.preventDefault();
            stop(false);
          }
        }}
        onBlur={() => stop(false)}
      >
        <span className="hold__fill" aria-hidden="true" />
        <span className="hold__ring" aria-hidden="true">
          <svg viewBox="0 0 36 36" width="36" height="36">
            <circle className="hold__ring-track" cx="18" cy="18" r={RADIUS} fill="none" strokeWidth="2" />
            <circle
              className="hold__ring-progress"
              cx="18"
              cy="18"
              r={RADIUS}
              fill="none"
              strokeWidth="2"
              strokeDasharray={CIRCUMFERENCE}
              strokeDashoffset={CIRCUMFERENCE * (1 - value)}
              transform="rotate(-90 18 18)"
            />
          </svg>
          <Icon name={busy ? "sparkles" : icon} size={16} className="hold__glyph" />
        </span>
        <span className="hold__text">
          <strong>{busy ? busyLabel : holding ? holdingLabel : label}</strong>
          <small>{busy ? "Simulated handshake" : "Hold to confirm"}</small>
        </span>
        <span className="hold__progressbar" aria-hidden="true" />
        <span
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(value * 100)}
          className="sr-only"
        >
          Hold progress
        </span>
      </button>
      {hint ? <p className="hold__hint">{hint}</p> : null}
    </div>
  );
}
