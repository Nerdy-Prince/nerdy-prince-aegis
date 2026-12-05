/**
 * Static art-deco microphone drawn in SVG. It renders instantly, acts as the poster
 * behind the WebGL hero, and becomes the permanent emblem under Low FX.
 */
export function EmblemStatic() {
  return (
    <svg className="emblem-static" viewBox="0 0 240 300" role="img" aria-label="Aegis broadcast emblem">
      <defs>
        <linearGradient id="brass" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#8c6a2e" />
          <stop offset="45%" stopColor="#e6c87e" />
          <stop offset="100%" stopColor="#a87d35" />
        </linearGradient>
        <radialGradient id="redGlow" cx="50%" cy="42%" r="60%">
          <stop offset="0%" stopColor="rgba(224,18,43,0.5)" />
          <stop offset="70%" stopColor="rgba(224,18,43,0)" />
        </radialGradient>
      </defs>

      <circle cx="120" cy="128" r="104" fill="url(#redGlow)" />

      {/* Sunburst rays */}
      <g opacity="0.5" stroke="url(#brass)" strokeWidth="0.7">
        {Array.from({ length: 24 }).map((_, index) => {
          const angle = (index / 24) * Math.PI * 2;
          const x1 = 120 + Math.cos(angle) * 46;
          const y1 = 128 + Math.sin(angle) * 46;
          const x2 = 120 + Math.cos(angle) * 100;
          const y2 = 128 + Math.sin(angle) * 100;
          return <line key={index} x1={x1} y1={y1} x2={x2} y2={y2} />;
        })}
      </g>

      <circle cx="120" cy="128" r="86" fill="none" stroke="url(#brass)" strokeWidth="0.8" opacity="0.55" />
      <circle cx="120" cy="128" r="70" fill="none" stroke="#e0122b" strokeWidth="0.6" opacity="0.4" />

      {/* Halo rings */}
      <ellipse cx="120" cy="120" rx="78" ry="22" fill="none" stroke="url(#brass)" strokeWidth="0.7" opacity="0.45" />

      {/* Mic head */}
      <rect x="76" y="66" width="88" height="76" rx="38" fill="#0f0c14" stroke="url(#brass)" strokeWidth="1.6" />
      <g stroke="url(#brass)" strokeWidth="0.9" opacity="0.85">
        {Array.from({ length: 7 }).map((_, index) => (
          <line key={index} x1="82" y1={78 + index * 9} x2="158" y2={78 + index * 9} />
        ))}
      </g>
      <ellipse cx="120" cy="104" rx="44" ry="38" fill="none" stroke="#e0122b" strokeWidth="0.6" opacity="0.35" />

      {/* Yoke */}
      <path d="M62 104c0 40 26 62 58 62s58-22 58-62" fill="none" stroke="url(#brass)" strokeWidth="2" opacity="0.8" />

      {/* Stem + collar + base */}
      <rect x="115" y="162" width="10" height="58" rx="4" fill="#0f0c14" stroke="url(#brass)" strokeWidth="1.2" />
      <ellipse cx="120" cy="170" rx="14" ry="5" fill="none" stroke="url(#brass)" strokeWidth="1" />
      <path
        d="M84 224h72l10 22H74z"
        fill="#15060b"
        stroke="url(#brass)"
        strokeWidth="1.6"
      />
      <ellipse cx="120" cy="224" rx="36" ry="8" fill="none" stroke="url(#brass)" strokeWidth="1.2" />

      {/* Nameplate */}
      <rect x="94" y="234" width="52" height="18" rx="2" fill="#0b0910" stroke="url(#brass)" strokeWidth="0.8" />
      <text
        x="120"
        y="247"
        textAnchor="middle"
        fill="url(#brass)"
        fontSize="11"
        fontFamily="Georgia, serif"
        letterSpacing="3"
      >
        NPA
      </text>
    </svg>
  );
}
