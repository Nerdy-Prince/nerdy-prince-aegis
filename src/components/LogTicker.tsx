import { useEffect, useRef, useState } from "react";

import { formatClock, kindLabel, shortHash } from "../lib/format";
import type { AuditEntry } from "../lib/contract";
import { useAegisStore } from "../store/useAegisStore";
import { useUiStore } from "../store/useUiStore";
import { Icon } from "./Icon";

const VISIBLE_ROWS = 5;

function SeverityDot({ severity }: { severity: AuditEntry["severity"] }) {
  return <span className={`tape__sev tape__sev--${severity}`} aria-hidden="true" />;
}

function Row({ entry, index }: { entry: AuditEntry; index: number }) {
  return (
    <div className="tape__row" style={{ animationDelay: `${index * 30}ms` }}>
      <span className="tape__time">{formatClock(entry.at)}</span>
      <span className="tape__kind">{kindLabel(entry.kind)}</span>
      <SeverityDot severity={entry.severity} />
      <span className="tape__message" title={entry.detail ?? entry.message}>
        {entry.message}
        {entry.simulated ? <span className="tape__sim">SIM</span> : null}
      </span>
      <span className="tape__hash" title={entry.hash}>
        #{shortHash(entry.hash)}
      </span>
    </div>
  );
}

/** The telegraph feed: every action, timestamped, newest first, pausable. */
export function LogTicker() {
  const audit = useAegisStore((state) => state.audit);
  const status = useAegisStore((state) => state.status);
  const paused = useUiStore((state) => state.tickerPaused);
  const setPaused = useUiStore((state) => state.setTickerPaused);
  const setRoute = useUiStore((state) => state.setRoute);

  const frozen = useRef<AuditEntry[]>(audit);
  if (!paused) frozen.current = audit;
  const rows = (paused ? frozen.current : audit).slice(0, VISIBLE_ROWS);

  const [, forceTick] = useState(0);
  useEffect(() => {
    if (!paused) return;
    const timer = window.setInterval(() => forceTick((value) => value + 1), 5000);
    return () => window.clearInterval(timer);
  }, [paused]);

  const chainOk = status?.audit.chainValid ?? true;

  return (
    <footer className="tape" aria-label="Activity journal">
      <div className="tape__meta">
        <div className="tape__title">
          <h2>Telegraph</h2>
          <span className="tape__live">{paused ? "paused" : "live"}</span>
        </div>
        <div className="deco-rule" aria-hidden="true">
          <span />
        </div>
        <div className="tape__meta-row">
          <span>Entries</span>
          <strong>{status?.audit.count ?? 0}</strong>
        </div>
        <div className="tape__meta-row">
          <span>Head</span>
          <strong className="mono">{shortHash(status?.audit.head ?? "", 10)}</strong>
        </div>
        <div className="tape__meta-actions">
          <button
            type="button"
            className="mini-btn"
            onClick={() => setPaused(!paused)}
            aria-pressed={paused}
            title={paused ? "Resume the feed" : "Pause the feed"}
          >
            <Icon name={paused ? "play" : "pause"} size={12} />
            {paused ? "Resume" : "Pause"}
          </button>
          <button type="button" className="mini-btn" onClick={() => setRoute("audit")}>
            <Icon name="external" size={12} />
            Full log
          </button>
        </div>
      </div>

      <div className="tape__stream">
        {rows.length === 0 ? (
          <div className="tape__empty">
            <Icon name="radio" size={16} />
            <span>Waiting for the first transmission…</span>
          </div>
        ) : (
          <div aria-live="polite">
            {rows.map((entry, index) => (
              <Row key={entry.id} entry={entry} index={index} />
            ))}
          </div>
        )}
      </div>

      <span className="sr-only">
        Audit chain {chainOk ? "intact" : "broken"}. {rows.length} most recent entries shown.
      </span>
    </footer>
  );
}
