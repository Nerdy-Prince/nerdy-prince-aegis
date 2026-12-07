# Design System — Calm Slate

The v0.6.0 redesign drops the neon "cyberpunk" look for a **calm, minimal** language. A
security tool should read as steady, not loud: a deep slate background, one restrained
indigo brand accent, and a strict colour language where **green means a real probe
passed**.

## 1. Palette (`app/src/theme.rs`)

| Token | Value | Use |
|-------|-------|-----|
| `BG0` | `#0A0B0F` | app base |
| `BG1` | `#101218` | top bar, nav, panels |
| `SURFACE` | `#161921` | cards |
| `SURFACE2` | `#1C202B` | raised surfaces (toasts, swatches) |
| `BRAND` | `#737BF6` | identity + primary actions (indigo) |
| `BRAND_HI` | `#9AA1FF` | brand text on dark |
| `SAFE` | `#34D399` | **confirmed** safety only |
| `WARN` | `#F5A524` | needs attention |
| `DANGER` | `#F2555A` | exposed / danger |
| `TEXT` | `#E7E9EE` | primary text |

There is exactly **one** identity hue (indigo). The old cyan maps to `SAFE`; violet and
magenta map to the brand. Colour is information, never decoration.

## 2. Typography

| Role | Face | Notes |
|------|------|-------|
| Display | Inter Bold | screen titles, the mark |
| Body | Inter (Regular / Medium / SemiBold) | prose, labels, buttons |
| Data | Space Mono | timestamps, hashes, metrics, uppercase eyebrows |

Fonts are bundled (`app/assets/fonts/`) — Inter + Space Mono — so nothing is fetched at
runtime and the app works offline.

## 3. Geometry & surface

- One soft vertical wash plus a whisper of a dot grid; no loud gradients or glows.
- Cards: 16 px radius, 1 px hairline border, flat `SURFACE` fill. Rows: 11 px.
- Buttons and inputs: 10–13 px radius, animated hover, 1 px press.
- The Aegis **mark** is a rounded shield outline with a soft green check — legible at 16 px.

## 4. Components (`app/src/widgets.rs`)

| Component | States | Rules |
|-----------|--------|-------|
| `action` | default / hover / active / focus / locked | locked = padlock + shake + not-allowed cursor; a click still reports so the app can explain *why* |
| `hold_to_confirm` | idle / holding / armed / cancelled | ring + fill + live %, "KEEP HOLDING" on early release, keyboard Space |
| `switch` | on / off / hover | animated knob, green when on |
| `segmented` | selected / hover | compact tab / segmented control |
| `chip` | ok / warn / alert / info / muted | warn/alert pulse very gently |
| `banner` | tone | title + plain-language body |
| `card_frame`, `row_frame`, `metric`, `data_row`, `spinner`, `progress_bar`, `nav_item` | — | shared surfaces |

Headless interaction tests cover `action`, `switch`, `hold_to_confirm` and `segmented`
(`cargo test -p aegis-app`).

## 5. Motion

- Hover/press states animate; switches and nav items ease.
- Busy work shows a sweeping progress rail in the top bar and a live elapsed timer.
- Everything still works with animation off; turning animation off drops CPU to near idle.

## 6. Screens

`Home · Connection · Split tunnel · Apps · Identity · Verify · Journal · Settings`.

- **Home** is the only screen most people need: a status ring, one plain-language
  sentence, one hold button, and the essentials.
- Technical screens are one click away; the truly optional (probe endpoints, module map)
  sit behind the **Advanced** toggle in the top bar.
- Every screen is reachable from `Ctrl/Cmd+K` (command palette).

## 7. Accessibility

- Contrast: body text on slate ≈ 13:1; brand on slate ≈ 8:1; red reserved for alerts.
- Focus: a brand ring is always drawn on focused controls.
- Hold interactions also work with the keyboard; the control shows live progress.
- Locked controls explain themselves instead of silently doing nothing.

## 8. Budget

Pure egui shapes — no web engine, no blur passes, no WebGL. Idle memory stays around
**~50–85 MB RSS** and the binary is ~11 MB. See `docs/STATE.md` for measured numbers.