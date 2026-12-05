// Low FX / reduced motion / parallax / localStorage-safe UI preferences.

const FX_KEY = "aegis.fx";
const SOUND_KEY = "aegis.sound";

function safeRead(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

function safeWrite(key: string, value: string): void {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    /* storage disabled — preferences simply do not persist */
  }
}

export function prefersReducedMotion(): boolean {
  return typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** Persisted Low FX preference (also forced when the OS asks for reduced motion). */
export function readLowFx(): boolean {
  return safeRead(FX_KEY) === "low";
}

export function writeLowFx(low: boolean): void {
  safeWrite(FX_KEY, low ? "low" : "full");
}

export function applyFx(low: boolean): void {
  document.documentElement.dataset.fx = low ? "low" : "full";
}

export function readSound(): boolean {
  return safeRead(SOUND_KEY) === "on";
}

export function writeSound(on: boolean): void {
  safeWrite(SOUND_KEY, on ? "on" : "off");
}

export function applyMotion(): void {
  document.documentElement.dataset.motion = prefersReducedMotion() ? "reduced" : "full";
}

/** True when heavy visuals are allowed. */
export function effectsEnabled(lowFx: boolean): boolean {
  return !lowFx && !prefersReducedMotion();
}

/** Pointer-driven CSS variables for layered depth. Returns a cleanup function. */
export function startParallax(): () => void {
  if (prefersReducedMotion()) return () => undefined;

  let pointerX = 0;
  let pointerY = 0;
  let frame = 0;

  const flush = () => {
    frame = 0;
    const root = document.documentElement;
    root.style.setProperty("--pointer-x", (pointerX * 0.5).toFixed(3));
    root.style.setProperty("--pointer-y", (pointerY * 0.5).toFixed(3));
  };

  const onMove = (event: PointerEvent) => {
    pointerX = (event.clientX / window.innerWidth) * 2 - 1;
    pointerY = (event.clientY / window.innerHeight) * 2 - 1;
    if (frame === 0) frame = window.requestAnimationFrame(flush);
  };

  window.addEventListener("pointermove", onMove, { passive: true });
  return () => {
    window.removeEventListener("pointermove", onMove);
    if (frame !== 0) window.cancelAnimationFrame(frame);
  };
}

/** Emit a short glitch pulse consumed by the 3D scene and CSS transitions. */
export function pulseGlitch(): void {
  window.dispatchEvent(new CustomEvent("aegis:glitch"));
}
