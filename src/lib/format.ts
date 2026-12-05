// Small formatting helpers shared by the dashboard, ticker, and status strip.

import type { AuditKind, AuditSeverity } from "./contract";

const KIND_LABELS: Record<AuditKind, string> = {
  system_boot: "boot",
  verification_run: "verify",
  shield_armed: "shield",
  shield_disarmed: "shield",
  settings_updated: "settings",
  permission_denied: "denied",
  demo: "demo",
  diagnostics: "journal",
};

const SEVERITY_LABELS: Record<AuditSeverity, string> = {
  info: "info",
  notice: "notice",
  verified: "verified",
  alert: "alert",
};

/** First `length` characters of a hash, for compact display. */
export function shortHash(hash: string, length = 8): string {
  if (hash.length <= length) return hash;
  return `${hash.slice(0, length)}…`;
}

/** `HH:MM:SS` in the machine's local zone. */
export function formatClock(input: string | number | Date): string {
  const date = input instanceof Date ? input : new Date(input);
  if (Number.isNaN(date.getTime())) return "--:--:--";
  return date.toLocaleTimeString(undefined, {
    hour12: false,
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

/** `HH:MM:SS` from a whole number of seconds. */
export function formatUptime(seconds: number): string {
  const safe = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const secs = safe % 60;
  return [hours, minutes, secs].map((part) => String(part).padStart(2, "0")).join(":");
}

/** `UTC+01:00` / `UTC-05:00` from a minute offset. */
export function formatOffset(minutes: number): string {
  const sign = minutes < 0 ? "-" : "+";
  const absolute = Math.abs(minutes);
  return `UTC${sign}${String(Math.floor(absolute / 60)).padStart(2, "0")}:${String(absolute % 60).padStart(2, "0")}`;
}

/** Human relative time such as `12s ago` for status copy. */
export function relativeFrom(input: string | null | undefined): string {
  if (!input) return "never";
  const then = new Date(input).getTime();
  if (Number.isNaN(then)) return "unknown";
  const seconds = Math.max(0, Math.round((Date.now() - then) / 1000));
  if (seconds < 5) return "just now";
  if (seconds < 60) return `${seconds}s ago`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.floor(hours / 24)}d ago`;
}

/** Short, readable label for an audit kind. */
export function kindLabel(kind: AuditKind): string {
  return KIND_LABELS[kind] ?? kind;
}

/** Short label for a severity. */
export function severityLabel(severity: AuditSeverity): string {
  return SEVERITY_LABELS[severity] ?? severity;
}

/** `Europe/Amsterdam` → `Amsterdam`. */
export function cityFromTimezone(timezone: string): string {
  const tail = timezone.split("/").pop() ?? timezone;
  return tail.replace(/_/g, " ");
}
