import { useBackgroundScene } from "../three/useScene";

/** Fullscreen ambient scene. Stays mounted but invisible under Low FX. */
export function BackdropCanvas() {
  const { canvasRef, ready, enabled } = useBackgroundScene();
  return <canvas ref={canvasRef} className="backdrop__canvas" data-ready={ready && enabled} aria-hidden="true" />;
}
