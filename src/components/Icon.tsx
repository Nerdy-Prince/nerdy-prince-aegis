import type { ReactElement, SVGProps } from "react";

export type IconName =
  | "shield"
  | "tunnel"
  | "globe"
  | "apps"
  | "proof"
  | "scroll"
  | "command"
  | "power"
  | "volume"
  | "volume-off"
  | "sparkles"
  | "lock"
  | "key"
  | "clock"
  | "check"
  | "alert"
  | "chevron-right"
  | "chevron-down"
  | "undo"
  | "play"
  | "pause"
  | "minimize"
  | "maximize"
  | "close"
  | "gear"
  | "search"
  | "info"
  | "arrow-right"
  | "radio"
  | "external"
  | "dots";

const GLYPHS: Record<IconName, ReactElement> = {
  shield: (
    <>
      <path d="M12 3l7.5 3.2v5.3c0 4.7-3.1 8-7.5 9.5-4.4-1.5-7.5-4.8-7.5-9.5V6.2z" />
      <path d="M12 8l3 1.3v2.2c0 1.9-1.2 3.3-3 4-1.8-.7-3-2.1-3-4v-2.2z" />
    </>
  ),
  tunnel: (
    <>
      <path d="M3 12h18" />
      <path d="M7 8l-4 4 4 4" />
      <path d="M17 8l4 4-4 4" />
    </>
  ),
  globe: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M3.5 12h17" />
      <path d="M12 3.5c2.6 3 2.6 14 0 17" />
      <path d="M12 3.5c-2.6 3-2.6 14 0 17" />
    </>
  ),
  apps: (
    <>
      <rect x="4" y="4" width="7" height="7" rx="1" />
      <rect x="13" y="4" width="7" height="7" rx="1" />
      <rect x="4" y="13" width="7" height="7" rx="1" />
      <rect x="13" y="13" width="7" height="7" rx="1" />
    </>
  ),
  proof: (
    <>
      <path d="M12 3l2.4 1.7 2.9-.3 1.1 2.7 2.7 1.1-.3 2.9L22.5 13l-1.7 2.4.3 2.9-2.7 1.1-1.1 2.7-2.9-.3L12 23.5l-2.4-1.7-2.9.3-1.1-2.7-2.7-1.1.3-2.9L1.5 13l1.7-2.4-.3-2.9 2.7-1.1 1.1-2.7 2.9.3z" />
      <path d="M8.6 12.2l2.3 2.3 4.5-4.6" />
    </>
  ),
  scroll: (
    <>
      <path d="M6.5 4h9l3.5 3.5V20h-12.5z" />
      <path d="M15.5 4v3.5H19" />
      <path d="M9.5 11h6.5M9.5 14h6.5M9.5 17h4" />
    </>
  ),
  command: (
    <>
      <path d="M9 9H7.2a2.2 2.2 0 110-4.4A2.2 2.2 0 019.4 6.8V9z" />
      <path d="M9 15v2.2a2.2 2.2 0 11-4.4 0A2.2 2.2 0 016.8 15H9z" />
      <path d="M15 9h1.8a2.2 2.2 0 100-4.4A2.2 2.2 0 0014.6 6.8V9z" />
      <path d="M15 15v2.2a2.2 2.2 0 104.4 0A2.2 2.2 0 0017.2 15H15z" />
      <rect x="9" y="9" width="6" height="6" rx="0.6" />
    </>
  ),
  power: (
    <>
      <path d="M12 3.5v8" />
      <path d="M7 6.8a7 7 0 109.9.1" />
    </>
  ),
  volume: (
    <>
      <path d="M4 9.5h3l4-3.5v12l-4-3.5H4z" />
      <path d="M14.5 9a4 4 0 010 6" />
      <path d="M17 6.5a7.5 7.5 0 010 11" />
    </>
  ),
  "volume-off": (
    <>
      <path d="M4 9.5h3l4-3.5v12l-4-3.5H4z" />
      <path d="M14.5 9.5l5 5M19.5 9.5l-5 5" />
    </>
  ),
  sparkles: (
    <>
      <path d="M11 4l1.4 4.1L16.5 9.5l-4.1 1.4L11 15l-1.4-4.1L5.5 9.5l4.1-1.4z" />
      <path d="M18 14l.8 2.2L21 17l-2.2.8L18 20l-.8-2.2L15 17l2.2-.8z" />
    </>
  ),
  lock: (
    <>
      <rect x="5" y="10.5" width="14" height="9.5" rx="1.4" />
      <path d="M8 10.5V7.8a4 4 0 018 0v2.7" />
      <path d="M12 14.5v2" />
    </>
  ),
  key: (
    <>
      <circle cx="8.5" cy="8.5" r="3.5" />
      <path d="M11.2 11.2L20 20" />
      <path d="M15.5 15.5l2-2M17.8 17.8l2-2" />
    </>
  ),
  clock: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 7.5V12l3.2 2" />
    </>
  ),
  check: <path d="M5 12.5l4.2 4.2L19 7" />,
  alert: (
    <>
      <path d="M12 4l8.5 15.5H3.5z" />
      <path d="M12 10v4" />
      <path d="M12 17.2v.1" />
    </>
  ),
  "chevron-right": <path d="M9.5 6l6 6-6 6" />,
  "chevron-down": <path d="M6 9.5l6 6 6-6" />,
  undo: (
    <>
      <path d="M8.5 7.5H15a4.2 4.2 0 010 8.4H9.2" />
      <path d="M11.5 4.5l-3 3 3 3" />
    </>
  ),
  play: <path d="M8 5.5l11 6.5-11 6.5z" />,
  pause: (
    <>
      <path d="M9 5.5v13M15 5.5v13" />
    </>
  ),
  minimize: <path d="M5 12h14" />,
  maximize: <rect x="5.5" y="5.5" width="13" height="13" rx="1" />,
  close: <path d="M6 6l12 12M18 6L6 18" />,
  gear: (
    <>
      <circle cx="12" cy="12" r="3.2" />
      <path d="M12 3.5l1.3 2.2 2.5-.5 1 2.4 2.4 1-.5 2.5L20.5 12l-1.8 1.4.5 2.5-2.4 1-1 2.4-2.5-.5L12 20.5l-1.3-2.2-2.5.5-1-2.4-2.4-1 .5-2.5L3.5 12l1.8-1.4-.5-2.5 2.4-1 1-2.4 2.5.5z" />
    </>
  ),
  search: (
    <>
      <circle cx="11" cy="11" r="6" />
      <path d="M15.6 15.6L20 20" />
    </>
  ),
  info: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 11v5.5" />
      <path d="M12 7.8v.1" />
    </>
  ),
  "arrow-right": (
    <>
      <path d="M4 12h15" />
      <path d="M14 7l5 5-5 5" />
    </>
  ),
  radio: (
    <>
      <path d="M12 13.5v7" />
      <circle cx="12" cy="12" r="1.6" />
      <path d="M8.6 8.8a4.8 4.8 0 016.8 0" />
      <path d="M5.8 6a8.8 8.8 0 0112.4 0" />
    </>
  ),
  external: (
    <>
      <path d="M13 5h6v6" />
      <path d="M19 5l-8 8" />
      <path d="M17 14v4.5H5.5V7H10" />
    </>
  ),
  dots: (
    <>
      <path d="M6 12h.1M12 12h.1M18 12h.1" strokeWidth="2.2" />
    </>
  ),
};

export interface IconProps extends Omit<SVGProps<SVGSVGElement>, "name"> {
  name: IconName;
  size?: number;
}

export function Icon({ name, size = 18, ...rest }: IconProps) {
  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth={1.4}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {GLYPHS[name]}
    </svg>
  );
}
