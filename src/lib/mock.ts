// In-memory backend for browser-only design previews.
//
// This exists so the UI can be developed and reviewed with `npm run dev` without the
// Tauri shell. It opens no sockets and writes no files, and it is excluded from
// production behaviour entirely: in a real window `ipc.ts` always uses Tauri.

import { IPC } from "./contract";
import type {
  AuditActor,
  AuditEntry,
  AuditKind,
  AuditSeverity,
  FeatureState,
  IpcErrorBody,
  LeakReport,
  NewAuditEvent,
  RegionProfile,
  Settings,
  ShieldStatus,
  SystemStatus,
} from "./contract";

const REGION_SEED: ReadonlyArray<Omit<RegionProfile, "utcOffsetMinutes"> & { offset: number }> = [
  { code: "nl", label: "Netherlands", city: "Amsterdam", timezone: "Europe/Amsterdam", offset: 60 },
  { code: "de", label: "Germany", city: "Frankfurt", timezone: "Europe/Berlin", offset: 60 },
  { code: "gb", label: "United Kingdom", city: "London", timezone: "Europe/London", offset: 0 },
  { code: "us", label: "United States", city: "New York", timezone: "America/New_York", offset: -300 },
  { code: "tr", label: "Türkiye", city: "Istanbul", timezone: "Europe/Istanbul", offset: 180 },
  { code: "ae", label: "United Arab Emirates", city: "Dubai", timezone: "Asia/Dubai", offset: 240 },
  { code: "sg", label: "Singapore", city: "Singapore", timezone: "Asia/Singapore", offset: 480 },
  { code: "jp", label: "Japan", city: "Tokyo", timezone: "Asia/Tokyo", offset: 540 },
];

const startedAt = Date.now();

let settings: Settings = {
  targetRegion: "nl",
  allowNetwork: false,
  proxy: {
    label: "Local proxy",
    kind: "socks5",
    host: "127.0.0.1",
    port: 1080,
    username: null,
    password: null,
    bypassLocal: true,
  },
  ipEchoUrl: "https://api.ipify.org?format=json",
  ipv6EchoUrl: "https://api64.ipify.org?format=json",
  dnsEchoUrl: "https://edns.ip-api.com/json",
  ntpServer: "pool.ntp.org",
  homeCountry: null,
  geoEchoUrl: "https://ipwho.is/",
  reputationEchoUrl: "http://ip-api.com/json/",
  rdapEchoUrl: "https://rdap.arin.net/registry/ip/",
  autoGuard: false,
  guardInterval: "fifteen_minutes",
  smartMode: false,
  bypass: {
    enabled: false,
    countries: [],
    domains: [],
    cidrs: [],
    forceTunnel: [],
    alwaysDirectPrivate: true,
  },
  keepSystemProxy: false,
  adminMode: true,
  killSwitch: false,
  tunnelEndpoints: [],
};
let armed = false;
let shieldSince: string | null = null;
const entries: AuditEntry[] = [];

function regionList(): RegionProfile[] {
  return REGION_SEED.map(({ offset, ...rest }) => ({ ...rest, utcOffsetMinutes: offset }));
}

function currentRegion(): RegionProfile {
  return regionList().find((region) => region.code === settings.targetRegion) ?? regionList()[0]!;
}

function hashOf(seq: number, message: string, prev: string): string {
  // Deterministic, non-cryptographic stand-in for the preview environment only.
  let hash = 0x811c9dc5 ^ seq;
  const input = `${message}|${prev}`;
  for (let index = 0; index < input.length; index += 1) {
    hash ^= input.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return `${hash.toString(16).padStart(8, "0")}`.repeat(8).slice(0, 64);
}

function append(event: NewAuditEvent): AuditEntry {
  const seq = entries.length + 1;
  const prevHash = seq === 1 ? "0".repeat(64) : entries[entries.length - 1]!.hash;
  const at = new Date().toISOString();
  const entry: AuditEntry = {
    seq,
    id: `mock-${seq}`,
    at,
    kind: event.kind,
    severity: event.severity,
    actor: event.actor,
    message: event.message,
    detail: event.detail ?? null,
    simulated: event.simulated,
    prevHash,
    hash: "",
  };
  entry.hash = hashOf(seq, `${entry.kind}|${entry.message}|${at}`, prevHash);
  entries.push(entry);
  return entry;
}

function seed(): void {
  if (entries.length > 0) return;
  append({
    kind: "system_boot",
    severity: "info",
    actor: "system",
    message: "Aegis core started in local-only mode.",
    detail: null,
    simulated: false,
  });
  append({
    kind: "diagnostics",
    severity: "verified",
    actor: "system",
    message: "Audit journal verified and sealed with a SHA-256 hash chain.",
    detail: null,
    simulated: false,
  });
  append({
    kind: "demo",
    severity: "notice",
    actor: "system",
    message: "Browser preview: network checks are simulated.",
    detail: null,
    simulated: true,
  });
}

function status(): SystemStatus {
  const region = currentRegion();
  const localOffset = -new Date().getTimezoneOffset();
  return {
    appVersion: "0.1.0",
    channel: "dev",
    demoBuild: true,
    localOnly: true,
    vault: "not_provisioned",
    audit: { count: entries.length, chainValid: true, head: entries[entries.length - 1]?.hash ?? "0".repeat(64) },
    shield: { state: armed ? "armed" : "standby", simulated: true, since: shieldSince },
    target: region,
    clock: {
      localOffsetMinutes: localOffset,
      targetOffsetMinutes: region.utcOffsetMinutes,
      offsetDeltaMinutes: localOffset - region.utcOffsetMinutes,
      aligned: localOffset === region.utcOffsetMinutes,
      driftMeasured: false,
    },
    lastVerified: { at: new Date().toISOString(), label: "preview" },
    uptimeSeconds: Math.floor((Date.now() - startedAt) / 1000),
    host: { os: "preview", arch: "web", totalMemoryMb: 0, cpuCores: 0 },
    permissions: [
      {
        id: "local_only",
        label: "Local-only mode",
        description: "All state stays on this device until a network feature is explicitly enabled.",
        enabled: true,
        locked: true,
        reason: "Hard-locked in this build: no network stack is linked.",
        risk: "low",
      },
      {
        id: "egress",
        label: "Network egress",
        description: "Allow a tunnel adapter to carry traffic off this device.",
        enabled: false,
        locked: true,
        reason: "Requires Feature 1 (System Tunnel) and an explicit consent flow.",
        risk: "critical",
      },
      {
        id: "telemetry",
        label: "Telemetry",
        description: "Send anonymous usage data to a remote service.",
        enabled: false,
        locked: true,
        reason: "Aegis has no telemetry by design. This switch will never exist.",
        risk: "low",
      },
    ],
    features: [
      card("system-tunnel", "01", "System Tunnel", "Route the whole machine through one exit, with a kill switch that fails closed.", "system"),
      card("identity-sync", "02", "Clock & Identity", "Align timezone, locale, and measured clock drift with the exit region.", "identity"),
      card("app-tunnel", "03", "Application Tunnel", "Give a single app its own path and profile, then verify it in isolation.", "application"),
    ],
  };
}

function card(
  id: string,
  index: string,
  title: string,
  summary: string,
  scope: "system" | "identity" | "application",
): SystemStatus["features"][number] {
  return {
    id,
    index,
    title,
    summary,
    state: "scaffolded" as FeatureState,
    scope,
    platforms: ["Windows", "Linux", "macOS"],
    command: id === "system-tunnel" ? "tunnel_connect" : id === "identity-sync" ? "identity_apply" : "app_scope_apply",
    contract: `ShieldFeature::enable(Scope::${scope[0]!.toUpperCase()}${scope.slice(1)})`,
  };
}

function leakReport(): LeakReport {
  const region = currentRegion();
  return {
    generatedAt: new Date().toISOString(),
    simulated: true,
    verdict: armed ? "simulated_preview" : "incomplete",
    checks: [
      { id: "egress", label: "Egress route", value: armed ? "No route (simulated)" : "Not routed", state: "unverified", detail: "No tunnel engine is installed in this build." },
      { id: "dns", label: "DNS resolver", value: "System default", state: "unverified", detail: "DNS takeover and leak probes arrive with Feature 1." },
      { id: "ipv6", label: "IPv6 exposure", value: "Unknown", state: "unsupported", detail: "Requires tunnel-level probes that do not exist yet." },
      { id: "timezone", label: "Timezone target", value: `${region.timezone} · UTC${region.utcOffsetMinutes >= 0 ? "+" : "-"}${String(Math.floor(Math.abs(region.utcOffsetMinutes) / 60)).padStart(2, "0")}:${String(Math.abs(region.utcOffsetMinutes) % 60).padStart(2, "0")}`, state: "simulated", detail: "Preview only — this build never changes system settings." },
      { id: "clock", label: "Clock drift", value: "Not measured", state: "unsupported", detail: "An NTP probe is required; it ships with Feature 2." },
    ],
    homeCountry: null,
    posture: null,
    exitQuality: null,
    detected: null,
  };
}

function reject(body: IpcErrorBody): never {
  throw body;
}

const delay = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Mock dispatcher mirroring the Rust command surface. */
export async function mockInvoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  seed();
  await delay(command === IPC.runLeakCheck || command === IPC.setShield ? 260 : 90);

  switch (command) {
    case IPC.systemStatus:
      return status() as T;
    case IPC.featureCards:
      return status().features as T;
    case IPC.permissions:
      return status().permissions as T;
    case IPC.regions:
      return regionList() as T;
    case IPC.auditLog: {
      const limit = Number(args?.limit ?? 60);
      return [...entries].reverse().slice(0, limit) as T;
    }
    case IPC.appendAudit: {
      const event = args?.event as NewAuditEvent;
      return append(event) as T;
    }
    case IPC.setShield: {
      const next = Boolean(args?.armed);
      if (next !== armed) {
        armed = next;
        shieldSince = new Date().toISOString();
        append({
          kind: next ? ("shield_armed" as AuditKind) : ("shield_disarmed" as AuditKind),
          severity: "notice" as AuditSeverity,
          actor: "demo" as AuditActor,
          message: next ? "Demo shield armed. No tunnel was established." : "Demo shield returned to standby.",
          detail: "Visual simulation only — Feature 1 provides the real engine.",
          simulated: true,
        });
      }
      const shield: ShieldStatus = { state: armed ? "armed" : "standby", simulated: true, since: shieldSince };
      return shield as T;
    }
    case IPC.runLeakCheck: {
      append({
        kind: "verification_run",
        severity: "notice",
        actor: "user",
        message: "Verification preview generated (simulated).",
        detail: "5 checks · no sockets opened",
        simulated: true,
      });
      return leakReport() as T;
    }
    case IPC.settings:
      return settings as T;
    case IPC.updateSettings: {
      const next = args?.settings as Settings;
      if (!regionList().some((region) => region.code === next.targetRegion)) {
        reject({ code: "AEGIS_INPUT_001", kind: "validation", message: `Unknown exit region: ${next.targetRegion}`, remediation: "Pick a region from the list.", retryable: true });
      }
      settings = next;
      append({
        kind: "settings_updated",
        severity: "info",
        actor: "user",
        message: `Exit region set to ${next.targetRegion.toUpperCase()}.`,
        detail: null,
        simulated: false,
      });
      return settings as T;
    }
    default:
      reject({ code: "AEGIS_CLIENT_002", kind: "client", message: `Unknown command: ${command}`, remediation: "This is a preview-only gap.", retryable: false });
  }
}
