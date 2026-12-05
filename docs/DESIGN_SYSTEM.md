# Design System — "Cyberpunk Radio Demon"

## 1. Palette

| Token | Value | Use |
|-------|-------|-----|
| `--bg-void` | `#07060A` | app base |
| `--static-gray` | `#2A2630` | panel strata, dividers |
| `--blood-red` | `#E0122B` | identity, primary action, energy |
| `--crimson-deep` | `#7A0A1A` | shadows, pressed states, depth |
| `--brass-gold` | `#C9A24B` | frames, hairlines, authority type |
| `--cyan-signal` | `#19F2E6` | **confirmed** safe/verified states only |
| `--bone` | `#EDE6D8` | primary text |

Derived tokens live in `src/styles/tokens.css`: glow alphas, panel gradients, bevels,
spacing scale (4 px base), radii (2–6 px, deco-sharp), z-index scale, motion curves.

## 2. Typography

| Role | Face | Notes |
|------|------|-------|
| Display | Poiret One | headlines, screen titles, emblem plate, 0.18–0.32em tracking |
| Data | JetBrains Mono | timestamps, hashes, metrics, uppercase labels |
| Body | Inter | prose, labels, buttons |

Fluid scale via `clamp()`: 12 / 13 / 15 / 18 / 24 / 34 / 52 px. Persian text uses the
system stack (no bundled Persian face yet); docs hold the bilingual mission copy.

## 3. Geometry & ornament

- Panels: sharp 3 px corners, 1 px gold hairline at 22% opacity, inner top highlight,
  double-line corner brackets on hero panels.
- Sunburst: 24-ray radial motif behind the emblem; rings echo broadcast towers.
- Brass rules: 1 px + 3 px double lines with a centered diamond.
- Frame: arch (rounded top) around the hero, with a plaque and "ON AIR" lamp.

## 4. Components

| Component | States | Rules |
|-----------|--------|-------|
| Button | default / hover / active / focus / disabled / busy | hover = gold sweep; active = 1 px mechanical press; red primary |
| HoldToConfirm | idle / holding / armed / error | 1.4 s hold, ring progress, keyboard Space/Enter, cancel on Escape/pointerleave |
| Panel | default / alert / verified / quiet | tone drives border and eyebrow color |
| StatusStrip | always visible | chips: audit, egress, vault, shield; window controls; drag regions |
| CommandPalette | closed / open / empty | Ctrl/Cmd+K, listbox semantics, fuzzy filter, arrows + Enter |
| LogTicker | live / paused | telegraph feed, newest first, severity color, hash short id |
| Modal | open / closing | focus trap, Esc, restore focus, backdrop |
| Toggle | on / off / locked | locked state explains *why*; never fake a switch |
| Toast | info / success / warn | undo action, auto-dismiss 8 s, aria-live |
| SignalBadge | verified / unverified / unsupported / simulated | cyan only for verified |
| NavRail | active / hover / stubbed | gold rail line, red active dot |

## 5. Motion

| Moment | Duration | Curve |
|--------|----------|-------|
| Hover sweep | 220 ms | ease-out |
| Panel entry | 600 ms, staggered 60 ms | `cubic-bezier(.16,1,.3,1)` |
| Hold ring | 1400 ms linear | linear |
| Route glitch | 180 ms | steps |
| CRT power-on | 900 ms once | ease-out |
| Emblem idle | 9 s loop | sine |

All motion has a reduced-motion variant (no transforms, instant states, static art).
**Low FX** disables WebGL, grain animation, blur, and non-essential transitions.

## 6. Accessibility

- Contrast: bone on void ≈ 15:1; gold on void ≈ 7:1; red reserved for large/bold text.
- Focus: 2 px cyan ring + 2 px offset, always visible, never removed.
- Hold interactions also work via keyboard; progress announced via `aria-valuenow`.
- Ticker is `aria-live="polite"` and pausable; alert entries are `role="alert"`.
- Palette and modal trap focus and restore it on close.
- Every icon-only control has an `aria-label` and tooltip.

## 7. 3D budget

| Layer | Cost |
|-------|------|
| Sunburst shader plane | 1 draw |
| Radio rings | 3 draws |
| Skyline line mesh | 1–2 draws |
| Dust points | 1 draw |
| Hero mic + yoke + stand | ~10 draws |
| Post pass | 1 draw |

DPR ≤ 1.75, no shadows/env maps, texture memory < 8 MB, RAF paused when hidden,
55 fps target with automatic DPR/post drop, static SVG fallback under Low FX.
