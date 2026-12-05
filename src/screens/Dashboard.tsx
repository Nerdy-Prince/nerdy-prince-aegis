import { formatOffset, relativeFrom } from "../lib/format";
import { useAegisStore } from "../store/useAegisStore";
import { Badge } from "../components/Badge";
import { Button } from "../components/Button";
import { EmblemStage } from "../components/EmblemStage";
import { FeatureDeck } from "../components/FeatureDeck";
import { HoldToConfirm } from "../components/HoldToConfirm";
import { Icon } from "../components/Icon";
import { Panel } from "../components/Panel";
import { PermissionPanel } from "../components/PermissionPanel";
import { SignalPanel } from "../components/SignalPanel";

function ErrorBanner() {
  const error = useAegisStore((state) => state.error);
  const clear = useAegisStore((state) => state.clearError);
  if (!error) return null;
  return (
    <div className="error-banner" role="alert">
      <Icon name="alert" size={16} />
      <div className="error-banner__text">
        <strong>{error.message}</strong>
        <span>{error.remediation}</span>
      </div>
      <button type="button" className="error-banner__close" onClick={clear} aria-label="Dismiss message">
        <Icon name="close" size={13} />
      </button>
    </div>
  );
}

function HeroConsole() {
  const status = useAegisStore((state) => state.status);
  const busy = useAegisStore((state) => state.busy);
  const arm = useAegisStore((state) => state.arm);
  const disarm = useAegisStore((state) => state.disarm);
  const verify = useAegisStore((state) => state.verify);

  const armed = status?.shield.state === "armed";
  const region = status?.target;
  const lastVerified = status?.lastVerified;

  return (
    <Panel
      className="hero-panel"
      ornate
      eyebrow="Command center · node 001"
      actions={
        <div className="hero-panel__badges">
          {status?.demoBuild ? <Badge tone="alert">Demo build</Badge> : null}
          <Badge tone={armed ? "info" : "muted"}>{armed ? "Shield armed · sim" : "Shield standby"}</Badge>
        </div>
      }
      bodyClassName="hero-panel__body"
    >
      <div className="hero">
        <EmblemStage armed={armed} />

        <div className="hero__copy">
          <span className="eyebrow eyebrow--red">
            <span className="hero__ping" aria-hidden="true" />
            Transmission secured
          </span>

          <h1 className="hero__title">
            Everything is in order.
            <em>You&rsquo;re in control.</em>
          </h1>

          <p className="hero__lede">
            Keep your network path, clock, timezone, and app scopes in agreement — so services see one coherent
            identity, and nothing leaves this machine without your word.
          </p>

          <div className="hero__meta">
            <div className="hero__meta-item">
              <span className="label">Exit region</span>
              <strong>
                {region ? (
                  <>
                    <span className="hero__flag">{region.code.toUpperCase()}</span>
                    {region.city}
                  </>
                ) : (
                  "—"
                )}
              </strong>
              <span className="mono faint">{region ? `${region.timezone} · ${formatOffset(region.utcOffsetMinutes)}` : "loading"}</span>
            </div>
            <div className="hero__meta-item">
              <span className="label">Last verified</span>
              <strong>{lastVerified?.label ?? "—"}</strong>
              <span className="mono faint">{relativeFrom(lastVerified?.at)}</span>
            </div>
            <div className="hero__meta-item">
              <span className="label">Egress</span>
              <strong className="cyan-text">None</strong>
              <span className="mono faint">local-only build</span>
            </div>
          </div>

          <div className="hero__actions">
            <HoldToConfirm
              id="aegis-hold"
              label={armed ? "Hold to disarm Aegis" : "Hold to arm Aegis"}
              holdingLabel={armed ? "Disengaging…" : "Engaging…"}
              tone={armed ? "gold" : "red"}
              icon={armed ? "undo" : "shield"}
              busy={busy === "arm" || busy === "disarm"}
              busyLabel={armed ? "Standing down…" : "Arming…"}
              onConfirm={() => {
                void (armed ? disarm() : arm());
              }}
              hint="Sensitive actions need a deliberate 1.4s hold — mouse or Space."
            />
            <Button variant="ghost" icon="proof" busy={busy === "verify"} onClick={() => void verify()}>
              Run verification
            </Button>
          </div>

          <p className="hero__foot">
            <Icon name="lock" size={12} />
            No traffic leaves this device. This build links no network stack; every check is labelled simulated.
          </p>
        </div>
      </div>
    </Panel>
  );
}

export function Dashboard() {
  const error = useAegisStore((state) => state.error);

  return (
    <div className="dashboard">
      {error ? <ErrorBanner /> : null}
      <section className="hero-grid">
        <HeroConsole />
        <div className="side-stack">
          <SignalPanel />
          <PermissionPanel />
        </div>
      </section>
      <FeatureDeck />
    </div>
  );
}
