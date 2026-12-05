import { useUiStore, type Route } from "../store/useUiStore";
import { Icon, type IconName } from "./Icon";

const ITEMS: ReadonlyArray<{ id: Route; label: string; icon: IconName }> = [
  { id: "command", label: "Command", icon: "power" },
  { id: "tunnels", label: "Tunnels", icon: "tunnel" },
  { id: "identity", label: "Identity", icon: "globe" },
  { id: "apps", label: "Apps", icon: "apps" },
  { id: "proof", label: "Proof", icon: "proof" },
  { id: "audit", label: "Audit", icon: "scroll" },
];

export function NavRail() {
  const route = useUiStore((state) => state.route);
  const setRoute = useUiStore((state) => state.setRoute);

  return (
    <nav className="rail" aria-label="Primary">
      <div className="rail__crest" aria-hidden="true">
        <span className="rail__crest-diamond" />
      </div>
      <div className="rail__nav">
        {ITEMS.map((item) => (
          <button
            key={item.id}
            type="button"
            className="rail__item"
            aria-current={route === item.id ? "page" : undefined}
            onClick={() => setRoute(item.id)}
          >
            <span className="rail__icon">
              <Icon name={item.icon} size={19} />
            </span>
            <span className="rail__label">{item.label}</span>
          </button>
        ))}
      </div>
      <div className="rail__spacer" />
      <div className="rail__foot" aria-hidden="true">
        <span className="rail__foot-rule" />
        <span className="rail__version">NPA · v0.1</span>
      </div>
    </nav>
  );
}
