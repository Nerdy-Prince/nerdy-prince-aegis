import { useAegisStore } from "../store/useAegisStore";
import { useUiStore, type Route } from "../store/useUiStore";
import { Badge } from "../components/Badge";
import { Button } from "../components/Button";
import { Icon, type IconName } from "../components/Icon";
import { Panel } from "../components/Panel";

const CONTENT: Record<
  Exclude<Route, "command">,
  { title: string; icon: IconName; blurb: string; featureId?: string; points: string[] }
> = {
  tunnels: {
    title: "System Tunnel",
    icon: "tunnel",
    featureId: "system-tunnel",
    blurb: "Route the whole machine through a chosen exit, with a kill switch that fails closed.",
    points: [
      "Engine adapter launched as a supervised sidecar.",
      "Kill switch: nftables · WFP · Network Extension.",
      "DNS takeover, IPv6 policy, and leak probes.",
      "Fail-closed state when health cannot be confirmed.",
    ],
  },
  identity: {
    title: "Clock & Identity",
    icon: "globe",
    featureId: "identity-sync",
    blurb: "Align timezone, locale, and measured clock drift with the exit region.",
    points: [
      "DST-aware offset comparison (already live on the dashboard).",
      "NTP drift probe with explicit network consent.",
      "Native apply/revert with a per-OS capability note.",
      "No per-app timezone spoofing where it would need injection.",
    ],
  },
  apps: {
    title: "Application Tunnel",
    icon: "apps",
    featureId: "app-tunnel",
    blurb: "Give a single app its own path and profile, then verify it in isolation.",
    points: [
      "Explicit app selection — no silent wildcard rules.",
      "Windows WFP · Linux cgroups/netns · macOS NECP.",
      "Profile = region + DNS + timezone/locale + proxy.",
      "Scoped verification and visible teardown.",
    ],
  },
  proof: {
    title: "Proof Center",
    icon: "proof",
    blurb: "A timestamped, exportable matrix of every claim the app makes.",
    points: [
      "Real checks for egress, DNS, IPv6, WebRTC, timezone, clock.",
      "Verified / Unverified / Unsupported — never a blanket green.",
      "Signed export bundle: audit head hash + report + version.",
      "Independent verification instructions.",
    ],
  },
  audit: {
    title: "Audit Journal",
    icon: "scroll",
    blurb: "The full telegraph feed: append-only, hash-chained, tamper-evident.",
    points: [
      "SHA-256 chain with startup verification.",
      "Broken chain freezes appends and raises an alert.",
      "Filter by severity, kind, or simulated marker.",
      "Export for review without exposing secrets.",
    ],
  },
};

export function StubScreen({ route }: { route: Exclude<Route, "command"> }) {
  const content = CONTENT[route];
  const setRoute = useUiStore((state) => state.setRoute);
  const openFeature = useUiStore((state) => state.openFeature);
  const audit = useAegisStore((state) => state.audit);

  return (
    <div className="stub">
      <Panel
        ornate
        eyebrow="Stage not yet wired"
        title={content.title}
        actions={<Badge tone="warn">Scaffolded</Badge>}
      >
        <div className="stub__layout">
          <div className="stub__crest" aria-hidden="true">
            <Icon name={content.icon} size={46} />
            <span className="stub__curtain" />
          </div>
          <div className="stub__copy">
            <p className="stub__blurb">{content.blurb}</p>
            <ul className="stub__list">
              {content.points.map((point) => (
                <li key={point}>
                  <Icon name="chevron-right" size={13} />
                  {point}
                </li>
              ))}
            </ul>
            <div className="stub__actions">
              <Button variant="primary" icon="power" onClick={() => setRoute("command")}>
                Back to command center
              </Button>
              {content.featureId ? (
                <Button variant="ghost" icon="external" onClick={() => openFeature(content.featureId!)}>
                  View integration contract
                </Button>
              ) : null}
              {route === "audit" ? (
                <span className="stub__note mono">
                  {audit.length} entries cached · {audit[0] ? `latest ${new Date(audit[0].at).toLocaleTimeString()}` : "no entries"}
                </span>
              ) : null}
            </div>
          </div>
        </div>
      </Panel>
    </div>
  );
}
