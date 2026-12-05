// The only module allowed to talk to the Rust shell.
//
// In a Tauri window every call goes through `invoke`. In a plain browser (design work,
// `npm run dev`) requests are served by an in-memory mock so the UI can be reviewed
// without the desktop shell. The mock never touches the filesystem or the network.

import { invoke } from "@tauri-apps/api/core";

import { IPC, type IpcErrorBody } from "./contract";
import type {
  AuditEntry,
  FeatureCard,
  LeakReport,
  NewAuditEvent,
  PermissionState,
  RegionProfile,
  Settings,
  ShieldStatus,
  SystemStatus,
} from "./contract";
import { mockInvoke } from "./mock";

/** True when running inside a Tauri window. */
export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** True when running the Vite dev server without the shell. */
export const isDevPreview = import.meta.env.DEV && !isTauri;

/** Error thrown for every failed command, typed from the Rust error body. */
export class IpcError extends Error {
  readonly code: string;
  readonly kind: string;
  readonly remediation: string;
  readonly retryable: boolean;

  constructor(body: IpcErrorBody) {
    super(body.message);
    this.name = "IpcError";
    this.code = body.code;
    this.kind = body.kind;
    this.remediation = body.remediation;
    this.retryable = body.retryable;
  }
}

function isErrorBody(value: unknown): value is IpcErrorBody {
  if (typeof value !== "object" || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return typeof candidate.code === "string" && typeof candidate.message === "string";
}

function normalizeError(error: unknown): IpcError {
  if (error instanceof IpcError) return error;
  if (isErrorBody(error)) return new IpcError(error);
  return new IpcError({
    code: "AEGIS_CLIENT_000",
    kind: "client",
    message: "The request could not be completed.",
    remediation: "Try again. If it keeps happening, restart Aegis.",
    retryable: true,
  });
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    if (isTauri) {
      return await invoke<T>(command, args);
    }
    if (isDevPreview) {
      return await mockInvoke<T>(command, args);
    }
    throw new IpcError({
      code: "AEGIS_CLIENT_001",
      kind: "client",
      message: "No backend is connected.",
      remediation: "Run Aegis inside its desktop shell.",
      retryable: false,
    });
  } catch (error) {
    throw normalizeError(error);
  }
}

/** Typed command surface. Nothing else in the app may import `invoke`. */
export const ipc = {
  getSystemStatus: () => call<SystemStatus>(IPC.systemStatus),
  getFeatureCards: () => call<FeatureCard[]>(IPC.featureCards),
  getPermissions: () => call<PermissionState[]>(IPC.permissions),
  getRegions: () => call<RegionProfile[]>(IPC.regions),
  getAuditLog: (limit?: number) => call<AuditEntry[]>(IPC.auditLog, limit === undefined ? undefined : { limit }),
  appendAuditEvent: (event: NewAuditEvent) => call<AuditEntry>(IPC.appendAudit, { event }),
  setShield: (armed: boolean) => call<ShieldStatus>(IPC.setShield, { armed }),
  runLeakCheck: () => call<LeakReport>(IPC.runLeakCheck),
  getSettings: () => call<Settings>(IPC.settings),
  updateSettings: (settings: Settings) => call<Settings>(IPC.updateSettings, { settings }),
};
