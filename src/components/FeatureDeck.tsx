import type { FeatureCard } from "../lib/contract";import { useAegisStore } from "../store/useAegisStore";
import { useUiStore } from "../store/useUiStore";
import { Badge } from "./Badge";
import { Icon, type IconName } from "./Icon";

const ICONS: Record<string, IconName> = {
  "system-tunnel": "tunnel",
  "identity-sync": "globe",
  "app-tunnel": "apps",
};

function Card({ card }: { card: FeatureCard }) {
  const openFeature = useUiStore((state) => state.openFeature);

  return (
    <button type="button" className="feature-card" onClick={() => openFeature(card.id)}>
      <span className="feature-card__sheen" aria-hidden="true" />
      <span className="feature-card__index" aria-hidden="true">
        {card.index}
      </span>
      <span className="feature-card__icon" aria-hidden="true">
        <Icon name={ICONS[card.id] ?? "sparkles"} size={22} />
      </span>
      <span className="feature-card__head">
        <span className="feature-card__title">{card.title}</span>
        <Badge tone="warn">Scaffolded</Badge>
      </span>
      <span className="feature-card__summary">{card.summary}</span>
      <span className="feature-card__foot">
        <span className="label">{card.scope}</span>
        <span className="feature-card__platforms">
          {card.platforms.map((platform) => (
            <span key={platform}>{platform.slice(0, 3).toUpperCase()}</span>
          ))}
        </span>
        <span className="feature-card__cta">
          Contract
          <Icon name="chevron-right" size={13} />
        </span>
      </span>
    </button>
  );
}

/** The three extension points from the brief, presented as stage cards. */
const EMPTY: FeatureCard[] = [];

export function FeatureDeck() {
  const features = useAegisStore((state) => state.status?.features) ?? EMPTY;

  return (
    <section className="deck" aria-label="Feature modules">
      <div className="deck__head">
        <span className="eyebrow">Pending modules</span>
        <span className="deck__rule" aria-hidden="true" />
        <span className="label">Extension points · P6 → P8</span>
      </div>
      <div className="deck__grid">
        {features.map((card) => (
          <Card key={card.id} card={card} />
        ))}
      </div>
    </section>
  );
}
