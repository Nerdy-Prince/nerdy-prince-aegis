// Idle detection for the "side app" use case.
//
// Aegis is meant to sit in the background while people work. When there is no input for
// a while we suspend the 3D scenes (freeing GPU buffers and JS memory) and wake them on
// the next interaction. The UI stays fully usable in the meantime.

export function watchIdle(timeoutMs: number, onChange: (idle: boolean) => void): () => void {
  let timer = 0;

  const reset = () => {
    window.clearTimeout(timer);
    onChange(false);
    timer = window.setTimeout(() => onChange(true), timeoutMs);
  };

  const events: Array<keyof WindowEventMap> = ["pointermove", "pointerdown", "keydown", "wheel", "touchstart"];
  for (const event of events) {
    window.addEventListener(event, reset, { passive: true });
  }
  window.addEventListener("focus", reset);

  reset();

  return () => {
    window.clearTimeout(timer);
    for (const event of events) {
      window.removeEventListener(event, reset);
    }
    window.removeEventListener("focus", reset);
  };
}
