import { useEffect, useMemo, useRef, useState } from "react";

import { filterItems, type PaletteItem } from "../lib/palette";
import { useAegisStore } from "../store/useAegisStore";
import { useUiStore, type Route } from "../store/useUiStore";
import { Icon, type IconName } from "./Icon";

interface Item extends PaletteItem {
  icon: IconName;
}

export function CommandPalette() {
  const open = useUiStore((state) => state.paletteOpen);
  const close = useUiStore((state) => state.closePalette);
  const setRoute = useUiStore((state) => state.setRoute);
  const lowFx = useUiStore((state) => state.lowFx);
  const setLowFx = useUiStore((state) => state.setLowFx);
  const sound = useUiStore((state) => state.sound);
  const toggleSound = useUiStore((state) => state.toggleSound);
  const tickerPaused = useUiStore((state) => state.tickerPaused);
  const setTickerPaused = useUiStore((state) => state.setTickerPaused);
  const openFeature = useUiStore((state) => state.openFeature);
  const openAbout = useUiStore((state) => state.openAbout);

  const status = useAegisStore((state) => state.status);
  const disarm = useAegisStore((state) => state.disarm);
  const verify = useAegisStore((state) => state.verify);

  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  const armed = status?.shield.state === "armed";

  const items = useMemo<Item[]>(() => {
    const navigate = (route: Route, label: string, icon: IconName): Item => ({
      id: `go-${route}`,
      label,
      group: "Navigate",
      icon,
      run: () => {
        setRoute(route);
        close();
      },
    });

    return [
      {
        id: "arm",
        label: armed ? "Shield is already armed" : "Arm the demo shield",
        group: "Shield",
        hint: "hold required",
        icon: "shield",
        disabled: armed,
        keywords: ["enable", "engage", "on", "protect"],
        run: () => {
          close();
          window.requestAnimationFrame(() => {
            const target = document.getElementById("aegis-hold");
            target?.scrollIntoView({ block: "center", behavior: "smooth" });
            target?.focus();
          });
        },
      },
      {
        id: "disarm",
        label: "Return shield to standby",
        group: "Shield",
        icon: "undo",
        disabled: !armed,
        keywords: ["disable", "off", "undo", "stop"],
        run: () => {
          void disarm(true);
          close();
        },
      },
      {
        id: "verify",
        label: "Run a verification preview",
        group: "Proof",
        icon: "proof",
        keywords: ["check", "leak", "test", "proof"],
        run: () => {
          void verify();
          close();
        },
      },
      navigate("command", "Go to Command Center", "power"),
      navigate("tunnels", "Go to Tunnels", "tunnel"),
      navigate("identity", "Go to Identity", "globe"),
      navigate("apps", "Go to Apps", "apps"),
      navigate("proof", "Go to Proof Center", "proof"),
      navigate("audit", "Open the audit journal", "scroll"),
      {
        id: "feature-system",
        label: "Feature 1 → System Tunnel contract",
        group: "Features",
        icon: "tunnel",
        run: () => {
          openFeature("system-tunnel");
          close();
        },
      },
      {
        id: "feature-identity",
        label: "Feature 2 → Clock & Identity contract",
        group: "Features",
        icon: "globe",
        run: () => {
          openFeature("identity-sync");
          close();
        },
      },
      {
        id: "feature-apps",
        label: "Feature 3 → Application Tunnel contract",
        group: "Features",
        icon: "apps",
        run: () => {
          openFeature("app-tunnel");
          close();
        },
      },
      {
        id: "fx",
        label: lowFx ? "Turn full visual effects on" : "Turn Low FX on",
        group: "Display",
        icon: "sparkles",
        keywords: ["performance", "gpu", "shader"],
        run: () => {
          setLowFx(!lowFx);
          close();
        },
      },
      {
        id: "sound",
        label: sound ? "Mute sound design" : "Enable sound design",
        group: "Display",
        icon: sound ? "volume" : "volume-off",
        run: () => {
          toggleSound();
          close();
        },
      },
      {
        id: "ticker",
        label: tickerPaused ? "Resume the telegraph feed" : "Pause the telegraph feed",
        group: "Display",
        icon: tickerPaused ? "play" : "pause",
        run: () => {
          setTickerPaused(!tickerPaused);
          close();
        },
      },
      {
        id: "about",
        label: "About this build",
        group: "Aegis",
        icon: "info",
        run: () => {
          openAbout();
          close();
        },
      },
    ];
  }, [
    armed,
    close,
    disarm,
    lowFx,
    openAbout,
    openFeature,
    setLowFx,
    setRoute,
    setTickerPaused,
    setRoute,
    sound,
    tickerPaused,
    toggleSound,
    verify,
  ]);

  const results = useMemo(() => filterItems(items, query) as Item[], [items, query]);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActive(0);
      window.requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [open]);

  useEffect(() => {
    setActive((current) => {
      const item = results[current];
      if (item && !item.disabled) return current;
      const firstEnabled = results.findIndex((entry) => !entry.disabled);
      return firstEnabled === -1 ? 0 : firstEnabled;
    });
  }, [results]);

  if (!open) return null;

  const enabled = results.filter((item) => !item.disabled);
  const move = (delta: number) => {
    if (enabled.length === 0) return;
    const currentId = results[active]?.id;
    let index = enabled.findIndex((item) => item.id === currentId);
    if (index === -1) index = 0;
    const next = (index + delta + enabled.length) % enabled.length;
    const nextId = enabled[next]!.id;
    setActive(results.findIndex((item) => item.id === nextId));
  };

  const runActive = () => {
    const item = results[active];
    if (!item || item.disabled) return;
    item.run();
  };

  return (
    <div className="palette-layer">
      <div className="palette-layer__scrim" onClick={close} />
      <div className="palette" role="dialog" aria-modal="true" aria-label="Command palette">
        <div className="palette__input">
          <Icon name="search" size={16} />
          <input
            ref={inputRef}
            value={query}
            placeholder="Type a command — arm, verify, audit, region…"
            aria-label="Search commands"
            aria-controls="palette-results"
            aria-activedescendant={results[active] ? `palette-item-${results[active]?.id}` : undefined}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "ArrowDown") {
                event.preventDefault();
                move(1);
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                move(-1);
              } else if (event.key === "Enter") {
                event.preventDefault();
                runActive();
              } else if (event.key === "Escape") {
                event.preventDefault();
                close();
              }
            }}
          />
          <kbd>esc</kbd>
        </div>

        <ul className="palette__results" id="palette-results" role="listbox" aria-label="Commands">
          {results.length === 0 ? (
            <li className="palette__empty">No command matches “{query}”.</li>
          ) : (
            results.map((item, index) => {
              const previous = results[index - 1];
              const showGroup = !previous || previous.group !== item.group;
              return (
                <li key={item.id}>
                  {showGroup ? <span className="palette__group">{item.group}</span> : null}
                  <button
                    type="button"
                    id={`palette-item-${item.id}`}
                    role="option"
                    aria-selected={index === active}
                    className={`palette__item ${index === active && !item.disabled ? "is-active" : ""}`}
                    data-disabled={item.disabled || undefined}
                    disabled={item.disabled}
                    onMouseEnter={() => setActive(index)}
                    onClick={runActive}
                  >
                    <Icon name={item.icon} size={15} />
                    <span className="palette__label">{item.label}</span>
                    {item.hint ? <span className="palette__hint">{item.hint}</span> : null}
                    <Icon name="arrow-right" size={13} className="palette__enter" />
                  </button>
                </li>
              );
            })
          )}
        </ul>

        <div className="palette__foot">
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd> navigate
          </span>
          <span>
            <kbd>↵</kbd> run
          </span>
          <span className="palette__foot-note">Sensitive actions always ask for a deliberate hold.</span>
        </div>
      </div>
    </div>
  );
}
