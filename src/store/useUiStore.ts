import { create } from "zustand";

import { applyFx, applyMotion, readLowFx, readSound, writeLowFx, writeSound } from "../lib/fx";
import { playTune } from "../lib/sound";

export type Route = "command" | "tunnels" | "identity" | "apps" | "proof" | "audit";

export const ROUTES: ReadonlyArray<{ id: Route; label: string }> = [
  { id: "command", label: "Command" },
  { id: "tunnels", label: "Tunnels" },
  { id: "identity", label: "Identity" },
  { id: "apps", label: "Apps" },
  { id: "proof", label: "Proof" },
  { id: "audit", label: "Audit" },
];

export interface UiState {
  route: Route;
  paletteOpen: boolean;
  lowFx: boolean;
  sound: boolean;
  tickerPaused: boolean;
  idle: boolean;
  featureId: string | null;
  aboutOpen: boolean;
  introDone: boolean;
  setRoute: (route: Route) => void;
  openPalette: () => void;
  closePalette: () => void;
  togglePalette: () => void;
  setLowFx: (low: boolean) => void;
  toggleSound: () => void;
  setTickerPaused: (paused: boolean) => void;
  setIdle: (idle: boolean) => void;
  openFeature: (id: string) => void;
  openAbout: () => void;
  closeModal: () => void;
  finishIntro: () => void;
}

export const useUiStore = create<UiState>((set, get) => ({
  route: "command",
  paletteOpen: false,
  lowFx: readLowFx(),
  sound: readSound(),
  tickerPaused: false,
  idle: false,
  featureId: null,
  aboutOpen: false,
  introDone: false,

  setRoute: (route) => {
    if (get().route === route) return;
    playTune(get().sound);
    set({ route });
  },

  openPalette: () => set({ paletteOpen: true }),
  closePalette: () => set({ paletteOpen: false }),
  togglePalette: () => set({ paletteOpen: !get().paletteOpen }),

  setLowFx: (low) => {
    writeLowFx(low);
    applyFx(low);
    set({ lowFx: low });
  },

  toggleSound: () => {
    const sound = !get().sound;
    writeSound(sound);
    set({ sound });
  },

  setTickerPaused: (paused) => set({ tickerPaused: paused }),
  setIdle: (idle) => {
    if (get().idle !== idle) set({ idle });
  },
  openFeature: (id) => set({ featureId: id, aboutOpen: false }),
  openAbout: () => set({ aboutOpen: true, featureId: null }),
  closeModal: () => set({ featureId: null, aboutOpen: false }),
  finishIntro: () => set({ introDone: true }),
}));

/** Apply persisted preferences to the document before the first paint. */
export function bootstrapUiPreferences(): void {
  applyFx(readLowFx());
  applyMotion();
}
