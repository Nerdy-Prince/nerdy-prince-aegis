import { formatOffset, relativeFrom } from "../lib/format";
import type { CheckState } from "../lib/contract";
import { useAegisStore } from "../store/useAegisStore";
import { Badge, type BadgeTone } from "./Badge";
import { Button } from "./Button";
import { Icon } from "./Icon";
import { Panel } from "./Panel";

const STATE_META: Record<CheckState, { tone: BadgeTone; label: string }> = {
  verified: { tone: "ok", label: "Verified" },
  unverified: { tone: "warn", label: "Unverified" },
  attention: { tone: "alert", label: "Needs attention" },
  unsupported: { tone: "muted", label: "Unsupported" },
  simulated: { tone: "info", label: "Simulated" },
};

export function SignalPanel() {
  const status = useAegisStore((state) => state.status);
  const report = useAegisStore((state) => state.report);
  const regions = useAegisStore((state) => state.regions);
  const busy = useAegisStore((state) => state.busy);
  const verify = useAegisStore((state) => state.verify);
  const setRegion = useAegisStore((state) => state.setRegion);

  const target = status?.target;
  const clock = status?.clock;

  return (
    <Panel
      eyebrow="Proof matrix"
      title="Signal integrity"
      tone={report ? "default" : "quiet"}
      actions={<Badge tone={report?.simulated ? "info" : "muted"}>{report ? "Simulated" : "Not run"}</Badge>}
      footer={
        <div className="signal__foot">
          <Icon name="info" size={13} />
          <span>
            {report
              ? "Preview only — no live probe has run. Proof Center (P9) performs real checks."
              : "Nothing is verified yet. Run a preview to see exactly which claims hold."}
          </span>
        </div>
      }
    >
      <div className="signal__region">
        <label className="label" htmlFor="region-select">
          Exit region
        </label>
        <div className="signal__select">
          <select
            id="region-select"
            value={target?.code ?? ""}
            disabled={busy === "region"}
            onChange={(event) => void setRegion(event.target.value)}
          >
            {regions.map((region) => (
              <option key={region.code} value={region.code}>
                {region.code.toUpperCase()} · {region.city} · {formatOffset(region.utcOffsetMinutes)}
              </option>
            ))}
          </select>
          <Icon name="chevron-down" size={13} />
        </div>
        <div className="signal__align">
          <span className="label">Clock alignment</span>
          <strong className={clock?.aligned ? "cyan-text" : "gold-text"}>
            {clock ? (clock.aligned ? "Offsets agree" : `${clock.offsetDeltaMinutes > 0 ? "+" : ""}${clock.offsetDeltaMinutes} min vs target`) : "—"}
          </strong>
        </div>
      </div>

      <div className="signal__checks">
        {report ? (
          report.checks.map((check) => {
            const meta = STATE_META[check.state];
            return (
              <div className="signal__row" key={check.id} title={check.detail}>
                <span className="signal__row-label">{check.label}</span>
                <span className="signal__row-value mono">{check.value}</span>
                <Badge tone={meta.tone}>{meta.label}</Badge>
              </div>
            );
          })
        ) : (
          <div className="signal__empty">
            <Icon name="radio" size={22} />
            <p>The scope is dark. Run a verification preview to populate the matrix.</p>
            <Button variant="ghost" size="sm" icon="proof" busy={busy === "verify"} onClick={() => void verify()}>
              Run verification
            </Button>
          </div>
        )}
      </div>

      {report ? (
        <div className="signal__band">
          <span>Generated {relativeFrom(report.generatedAt)}</span>
          <span className="mono">{report.verdict.replace(/_/g, " ")}</span>
        </div>
      ) : null}
    </Panel>
  );
}
