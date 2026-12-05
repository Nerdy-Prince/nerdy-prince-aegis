import { useUiStore } from "../store/useUiStore";
import { useHeroScene } from "../three/useScene";
import { EmblemStatic } from "./EmblemStatic";

export interface EmblemStageProps {
  armed: boolean;
}

/** Brass arch frame, sunburst bed, static emblem, and the live WebGL hero. */
export function EmblemStage({ armed }: EmblemStageProps) {
  const { canvasRef, ready, enabled } = useHeroScene();
  const lowFx = useUiStore((state) => state.lowFx);

  return (
    <div className="emblem" data-armed={armed || undefined}>
      <div className="emblem__onair" aria-hidden="true">
        <span className="emblem__lamp" />
        <span>{armed ? "Aegis live" : "On air"}</span>
      </div>

      <div className="emblem__frame">
        <div className="emblem__bed" aria-hidden="true" />
        <EmblemStatic />
        <canvas ref={canvasRef} className="emblem__canvas" data-ready={ready && enabled} aria-hidden="true" />
        <div className="emblem__scan" aria-hidden="true" />
        <span className="emblem__badge">{lowFx ? "Low FX" : "Broadcast"}</span>
      </div>

      <div className="emblem__plate" aria-hidden="true">
        <span className="emblem__rivet" />
        <span className="emblem__plate-text">AEGIS · MODEL 01</span>
        <span className="emblem__rivet" />
      </div>
    </div>
  );
}
