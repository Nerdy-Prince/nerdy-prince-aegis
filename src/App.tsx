import { useEffect } from "react";

import { BackdropCanvas } from "./components/BackdropCanvas";
import { BootOverlay } from "./components/BootOverlay";
import { CommandPalette } from "./components/CommandPalette";
import { Icon } from "./components/Icon";
import { LogTicker } from "./components/LogTicker";
import { Modal } from "./components/Modal";
import { NavRail } from "./components/NavRail";
import { StatusStrip } from "./components/StatusStrip";
import { ToastHost } from "./components/ToastHost";
import { applyMotion, pulseGlitch, startParallax } from "./lib/fx";
import { watchIdle } from "./lib/idle";
import { glitchStage, revealStage } from "./lib/motion";
import { useAegisStore } from "./store/useAegisStore";
import { useUiStore } from "./store/useUiStore";
import { Dashboard } from "./screens/Dashboard";
import { StubScreen } from "./screens/StubScreen";

function FeatureModal() {
  const featureId = useUiStore((state) => state.featureId);
  const closeModal = useUiStore((state) => state.closeModal);
  const card = useAegisStore((state) => state.status?.features.find((feature) => feature.id === featureId));

  return (
    <Modal
      open={Boolean(featureId && card)}
      onClose={closeModal}
      eyebrow={`Extension point · ${card?.index ?? ""}`}
      title={card?.title ?? "Feature contract"}
      footer={
        <span className="modal__foot-note">
          Implement the adapter, flip <code>FeatureState</code> to <code>ready</code>, and this card leaves the scaffold deck.
        </span>
      }
    >
      {card ? (
        <div className="contract">
          <p className="contract__summary">{card.summary}</p>
          <dl className="contract__grid">
            <div>
              <dt>Scope</dt>
              <dd>{card.scope}</dd>
            </div>
            <div>
              <dt>Command</dt>
              <dd className="mono">{card.command}</dd>
            </div>
            <div>
              <dt>Platforms</dt>
              <dd>{card.platforms.join(" · ")}</dd>
            </div>
          </dl>
          <div className="contract__code">
            <span className="label">Domain contract</span>
            <code>{card.contract}</code>
          </div>
          <p className="contract__note">
            The dashboard already renders whatever this registry returns — no markup change is required when the
            adapter becomes real.
          </p>
        </div>
      ) : null}
    </Modal>
  );
}

function AboutModal() {
  const aboutOpen = useUiStore((state) => state.aboutOpen);
  const closeModal = useUiStore((state) => state.closeModal);
  const status = useAegisStore((state) => state.status);

  return (
    <Modal open={aboutOpen} onClose={closeModal} eyebrow="Nerdy Prince" title="About Aegis" width={520}>
      <div className="about">
        <p>
          A local-first command center for people living under network discrimination. Red is identity, brass is
          craft, cyan is confirmed safety — nothing else is allowed to look safe.
        </p>
        <dl className="contract__grid">
          <div>
            <dt>Version</dt>
            <dd className="mono">{status?.appVersion ?? "0.1.0"}</dd>
          </div>
          <div>
            <dt>Channel</dt>
            <dd className="mono">{status?.channel ?? "dev"}</dd>
          </div>
          <div>
            <dt>Build</dt>
            <dd className="mono">{status?.demoBuild ? "demo" : "release"}</dd>
          </div>
        </dl>
        <p className="about__note">
          <Icon name="lock" size={13} /> Local-only · no telemetry · no remote code. Audit chain{" "}
          {status?.audit.chainValid ? "intact" : "broken"}.
        </p>
      </div>
    </Modal>
  );
}

export default function App() {
  const route = useUiStore((state) => state.route);
  const lowFx = useUiStore((state) => state.lowFx);
  const togglePalette = useUiStore((state) => state.togglePalette);
  const init = useAegisStore((state) => state.init);
  const settingsSummary = useAegisStore((state) => state.settings?.targetRegion);

  useEffect(() => {
    void init();
  }, [init]);

  useEffect(() => {
    const stop = startParallax();
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        togglePalette();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      stop();
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [togglePalette]);

  useEffect(() => {
    applyMotion();
    const query = window.matchMedia("(prefers-reduced-motion: reduce)");
    const handler = () => applyMotion();
    query.addEventListener("change", handler);
    return () => query.removeEventListener("change", handler);
  }, []);

  // Suspend the 3D scenes after two idle minutes; wake on the next interaction.
  useEffect(() => {
    return watchIdle(120_000, (idle) => useUiStore.getState().setIdle(idle));
  }, []);

  useEffect(() => {
    pulseGlitch();
    const root = document.getElementById("main-stage");
    if (!root) return;
    const handle = window.requestAnimationFrame(() => {
      glitchStage(root, lowFx);
      revealStage(root, lowFx);
    });
    return () => window.cancelAnimationFrame(handle);
  }, [route, lowFx]);

  return (
    <>
      <div className="backdrop" aria-hidden="true">
        <div className="backdrop__static" />
        <BackdropCanvas />
        <div className="backdrop__grid" />
        <div className="backdrop__glow" />
        <div className="backdrop__fade" />
      </div>

      <div className="fx-layer fx-layer--atmos" aria-hidden="true" />

      <a className="skip-link" href="#main-stage">
        Skip to main content
      </a>

      <div className="app-shell">
        <StatusStrip />
        <NavRail />
        <main className="viewport" id="main-stage" tabIndex={-1} data-region={settingsSummary}>
          {route === "command" ? <Dashboard /> : <StubScreen route={route} />}
        </main>
        <LogTicker />
      </div>

      <CommandPalette />
      <FeatureModal />
      <AboutModal />
      <ToastHost />
      <BootOverlay />
    </>
  );
}
