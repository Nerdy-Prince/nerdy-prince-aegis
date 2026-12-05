import { isTauri } from "../lib/ipc";
import { Icon } from "./Icon";

async function currentWindow() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow();
}

/** Custom window controls (the shell runs undecorated for the full visual identity). */
export function WindowControls() {
  const enabled = isTauri;

  const run = (action: "minimize" | "maximize" | "close") => async () => {
    if (!enabled) return;
    const window = await currentWindow();
    if (action === "minimize") await window.minimize();
    if (action === "maximize") await window.toggleMaximize();
    if (action === "close") await window.close();
  };

  return (
    <div className="win-controls" aria-label="Window controls">
      <button
        type="button"
        className="win-btn"
        onClick={run("minimize")}
        disabled={!enabled}
        title={enabled ? "Minimize" : "Available in the desktop shell"}
        aria-label="Minimize window"
      >
        <Icon name="minimize" size={14} />
      </button>
      <button
        type="button"
        className="win-btn"
        onClick={run("maximize")}
        disabled={!enabled}
        title={enabled ? "Maximize" : "Available in the desktop shell"}
        aria-label="Maximize window"
      >
        <Icon name="maximize" size={12} />
      </button>
      <button
        type="button"
        className="win-btn win-btn--close"
        onClick={run("close")}
        disabled={!enabled}
        title={enabled ? "Close" : "Available in the desktop shell"}
        aria-label="Close window"
      >
        <Icon name="close" size={14} />
      </button>
    </div>
  );
}
