import { Icon } from "./Icon";

export interface ToggleProps {
  checked: boolean;
  onChange?: (checked: boolean) => void;
  disabled?: boolean;
  locked?: boolean;
  label: string;
  labelId?: string;
}

/** A brass switch. Locked toggles stay focusable and explain themselves via `title`. */
export function Toggle({ checked, onChange, disabled = false, locked = false, label, labelId }: ToggleProps) {
  const isDisabled = disabled || locked;
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      aria-labelledby={labelId}
      className="toggle"
      data-checked={checked || undefined}
      data-locked={locked || undefined}
      disabled={isDisabled}
      onClick={() => onChange?.(!checked)}
    >
      <span className="toggle__track" aria-hidden="true">
        <span className="toggle__knob" />
      </span>
      <span className="toggle__state" aria-hidden="true">
        {locked ? <Icon name="lock" size={12} /> : checked ? "ON" : "OFF"}
      </span>
    </button>
  );
}
