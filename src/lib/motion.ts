// GSAP stage motion: panels and cards arrive like shutters lifting, with depth.
//
// Motion is skipped under reduced-motion and Low FX, where the static CSS layout is
// already complete — no element is ever left hidden waiting for an animation.

import gsap from "gsap";

import { effectsEnabled } from "./fx";

export function revealStage(root: HTMLElement, lowFx: boolean): void {
  if (!effectsEnabled(lowFx)) return;

  const targets = root.querySelectorAll<HTMLElement>(".panel, .feature-card, .emblem");
  if (targets.length === 0) return;

  gsap.killTweensOf(targets);
  gsap.fromTo(
    targets,
    { opacity: 0, y: 22, filter: "blur(6px)" },
    {
      opacity: 1,
      y: 0,
      filter: "blur(0px)",
      duration: 0.62,
      stagger: 0.055,
      ease: "power3.out",
      clearProps: "filter,transform",
      overwrite: "auto",
    },
  );
}

/** A short glitch pulse for route changes, expressed on the stage content. */
export function glitchStage(root: HTMLElement, lowFx: boolean): void {
  if (!effectsEnabled(lowFx)) return;
  const targets = root.querySelectorAll<HTMLElement>(".panel--ornate, .stub");
  if (targets.length === 0) return;
  gsap.fromTo(
    targets,
    { x: -4, opacity: 0.55 },
    { x: 0, opacity: 1, duration: 0.22, ease: "steps(3)", overwrite: "auto" },
  );
}
