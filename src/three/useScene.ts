import { useEffect, useRef, useState } from "react";

import { effectsEnabled } from "../lib/fx";
import { useUiStore } from "../store/useUiStore";

interface SceneHandle {
  dispose: () => void;
}

type SceneFactory = (canvas: HTMLCanvasElement, onReady: () => void) => SceneHandle;

/**
 * Mounts a WebGL scene lazily: the Three.js chunk is only downloaded when effects are
 * enabled, so Low FX and reduced-motion users never pay for it.
 */
function useLazyScene(factory: () => Promise<{ create: SceneFactory }>) {
  const lowFx = useUiStore((state) => state.lowFx);
  const idle = useUiStore((state) => state.idle);
  const enabled = effectsEnabled(lowFx) && !idle;
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    if (!enabled) {
      setReady(false);
      return;
    }
    const canvas = canvasRef.current;
    if (!canvas) return;

    let disposed = false;
    let handle: SceneHandle | null = null;

    factory()
      .then((module) => {
        if (disposed || !canvasRef.current) return;
        handle = module.create(canvasRef.current, () => setReady(true));
      })
      .catch(() => setReady(false));

    return () => {
      disposed = true;
      handle?.dispose();
      setReady(false);
    };
    // `factory` is a stable module loader.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [enabled]);

  return { canvasRef, ready, enabled };
}

export function useBackgroundScene() {
  return useLazyScene(() => import("../three/BackgroundScene").then((module) => ({ create: module.createBackgroundScene })));
}

export function useHeroScene() {
  return useLazyScene(() => import("../three/HeroScene").then((module) => ({ create: module.createHeroScene })));
}
