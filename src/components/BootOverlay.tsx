import { useEffect } from "react";

import { BrandMark } from "./BrandMark";
import { useUiStore } from "../store/useUiStore";
import { prefersReducedMotion } from "../lib/fx";

/** A one-time CRT power-on flourish. Skipped under Low FX and reduced motion. */
export function BootOverlay() {
  const lowFx = useUiStore((state) => state.lowFx);
  const introDone = useUiStore((state) => state.introDone);
  const finishIntro = useUiStore((state) => state.finishIntro);
  const skip = lowFx || prefersReducedMotion();

  useEffect(() => {
    const timer = window.setTimeout(finishIntro, skip ? 0 : 1150);
    return () => window.clearTimeout(timer);
  }, [finishIntro, skip]);

  if (introDone || skip) return null;

  return (
    <div className="boot" aria-hidden="true">
      <div className="boot__inner">
        <BrandMark className="boot__mark" />
        <span className="boot__word">Nerdy Prince Aegis</span>
        <span className="boot__tag">ON AIR · establishing local node</span>
      </div>
    </div>
  );
}
