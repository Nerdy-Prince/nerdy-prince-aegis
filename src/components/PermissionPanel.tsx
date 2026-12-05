import type { RiskLevel } from "../lib/contract";
import { useAegisStore } from "../store/useAegisStore";
import { Badge, type BadgeTone } from "./Badge";
import { Icon } from "./Icon";
import { Panel } from "./Panel";
import { Toggle } from "./Toggle";

import type { PermissionState } from "../lib/contract";

const RISK: Record<RiskLevel, { tone: BadgeTone; label: string }> = {
  low: { tone: "muted", label: "Low" },
  elevated: { tone: "warn", label: "Elevated" },
  critical: { tone: "alert", label: "Critical" },
};

const EMPTY: PermissionState[] = [];

/** The consent envelope. Nothing here is a fake switch: locked rows say why. */
export function PermissionPanel() {
  const permissions = useAegisStore((state) => state.status?.permissions) ?? EMPTY;

  return (
    <Panel
      eyebrow="Consent envelope"
      title="Permissions"
      actions={<Badge tone="ok">Local-first</Badge>}
      footer={
        <div className="permission__foot">
          <Icon name="lock" size={13} />
          <span>Nothing leaves this device. Network features must be explicitly enabled, and every grant is audited.</span>
        </div>
      }
    >
      <ul className="permission__list">
        {(permissions ?? []).map((permission) => {
          const risk = RISK[permission.risk];
          return (
            <li className="permission__row" key={permission.id} data-locked={permission.locked || undefined}>
              <div className="permission__text">
                <div className="permission__title">
                  <span>{permission.label}</span>
                  <Badge tone={risk.tone}>{risk.label}</Badge>
                </div>
                <p>
                  {permission.description}
                  {permission.reason ? <em>{permission.reason}</em> : null}
                </p>
              </div>
              <Toggle
                label={permission.label}
                checked={permission.enabled}
                locked={permission.locked}
                disabled={permission.locked}
              />
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}
