import { useEffect, useRef, useState } from "react";

import { formatClock, formatUptime, relativeFrom } from "../lib/format";
import { useAegisStore } from "../store/useAegisStore";
import { useUiStore } from "../store/useUiStore";
import type { VaultState } from "../lib/contract";
import { Badge } from "./Badge";
import { BrandMark } from "./BrandMark";
import { Icon } from "./Icon";
import { WindowControls } from "./WindowControls";

const VAULT_LABEL: Record<VaultState, string> = {
  not_provisioned: "Not provisioned",
  sealed: "Sealed",
  unlocked: "Unlocked",
};

function chipTone(condition: boolean, warnWhenFalse = true) {
  if (condition) return "ok";
  return warnWhenFalse ? "warn" : "muted";
}

export function StatusStrip() {
  const status = useAegisStore((state) => state.status);
  const lowFx = useUiStore((state) => state.lowFx);
  const sound = useUiStore((state) => state.sound);
  const setLowFx = useUiStore((state) => state.setLowFx);
  const toggleSound = useUiStore((state) => state.toggleSound);
  const openPalette = useUiStore((state) => state.openPalette);

  const [now, setNow] = useState(() => new Date());
  const base = useRef({ at: Date.now(), seconds: 0 });

  useEffect(() => {
    const timer = window.setInterval(() => setNow(new Date()), 1000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    if (status) base.current = { at: Date.now(), seconds: status.uptimeSeconds };
  }, [status]);

  const uptime = base.current.seconds + Math.floor((Date.now() - base.current.at) / 1000);
  const armed = status?.shield.state === "armed";
  const journalOk = status?.audit.chainValid ?? true;

  return (
    <header className="strip">
      <div className="strip__brand" data-tauri-drag-region>
        <BrandMark className="brand-mark" />
        <span className="brand-text">
          <span className="brand-text__name">
            Nerdy <em>Prince</em>
          </span>
          <span className="brand-text__sub">Aegis</span>
        </span>
      </div>

      <div className="strip__chips">
        <div className={`chip chip--${chipTone(true)}`}>
          <span className="chip__dot" aria-hidden="true" />
          <span className="chip__body">
            <span className="chip__label">Node</span>
            <span className="chip__value">{status ? "Local only" : "Connecting"}</span>
          </span>
        </div>

        <div className={`chip chip--${journalOk ? "ok" : "alert"}`}>
          <span className="chip__dot" aria-hidden="true" />
          <span className="chip__body">
            <span className="chip__label">Journal</span>
            <span className="chip__value">{journalOk ? "Chain intact" : "Chain broken"}</span>
          </span>
        </div>

        <div className={`chip chip--${status?.vault === "sealed" ? "ok" : "warn"}`}>
          <span className="chip__dot" aria-hidden="true" />
          <span className="chip__body">
            <span className="chip__label">Vault</span>
            <span className="chip__value">{status ? VAULT_LABEL[status.vault] : "Checking"}</span>
          </span>
        </div>

        <div className={`chip chip--${armed ? "warn" : "muted"}`}>
          <span className="chip__dot" aria-hidden="true" />
          <span className="chip__body">
            <span className="chip__label">Shield</span>
            <span className="chip__value">{armed ? "Armed · sim" : "Standby"}</span>
          </span>
        </div>
      </div>

      <div className="strip__grip" data-tauri-drag-region />

      <div className="strip__right">
        <div className="strip__clock">
          <strong className="mono">{formatClock(now)}</strong>
          <span>uptime {formatUptime(uptime)}</span>
        </div>

        <button
          type="button"
          className={`icon-btn ${lowFx ? "icon-btn--on" : ""}`}
          aria-pressed={lowFx}
          onClick={() => setLowFx(!lowFx)}
          title={lowFx ? "Low FX is on — WebGL and grain disabled" : "Low FX is off — full visual effects"}
        >
          <Icon name="sparkles" size={15} />
          <span>FX {lowFx ? "low" : "full"}</span>
        </button>

        <button
          type="button"
          className={`icon-btn ${sound ? "icon-btn--on" : ""}`}
          aria-pressed={sound}
          onClick={toggleSound}
          title={sound ? "Sound design on" : "Sound design off (default)"}
        >
          <Icon name={sound ? "volume" : "volume-off"} size={15} />
          <span>{sound ? "On" : "Muted"}</span>
        </button>

        <button type="button" className="palette-hint" onClick={openPalette} title="Open the command palette">
          <Icon name="search" size={13} />
          <span>Command</span>
          <kbd>Ctrl K</kbd>
        </button>

        <WindowControls />
      </div>

      {status ? (
        <span className="sr-only">
          Journal {journalOk ? "intact" : "broken"}, vault {VAULT_LABEL[status.vault]}, shield{" "}
          {armed ? "armed in simulation" : "on standby"}, last verified {relativeFrom(status.lastVerified?.at)}.
        </span>
      ) : (
        <Badge tone="muted" className="sr-only">
          Loading status
        </Badge>
      )}
    </header>
  );
}
