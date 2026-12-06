import { create } from "zustand";

import type {
  AuditEntry,
  LeakReport,
  RegionProfile,
  Settings,
  SystemStatus,
} from "../lib/contract";
import { IpcError, ipc } from "../lib/ipc";
import { playLock, playTune } from "../lib/sound";
import { useUiStore } from "./useUiStore";

type Busy = "arm" | "disarm" | "verify" | "region" | null;

export interface Toast {
  id: string;
  tone: "info" | "success" | "warn";
  title: string;
  body?: string;
  actionLabel?: string;
  onAction?: () => void;
}

export interface AegisState {
  status: SystemStatus | null;
  audit: AuditEntry[];
  regions: RegionProfile[];
  settings: Settings | null;
  report: LeakReport | null;
  loading: boolean;
  busy: Busy;
  error: { message: string; remediation: string } | null;
  toast: Toast | null;
  init: () => Promise<void>;
  refreshStatus: () => Promise<void>;
  refreshAudit: () => Promise<void>;
  arm: () => Promise<void>;
  disarm: (quiet?: boolean) => Promise<void>;
  verify: () => Promise<void>;
  setRegion: (code: string) => Promise<void>;
  dismissToast: () => void;
  clearError: () => void;
}

function describe(error: unknown): { message: string; remediation: string } {
  if (error instanceof IpcError) {
    return { message: error.message, remediation: error.remediation };
  }
  return {
    message: "Something interrupted that action.",
    remediation: "Try again. If it persists, restart Aegis.",
  };
}

let toastCounter = 0;

export const useAegisStore = create<AegisState>((set, get) => ({
  status: null,
  audit: [],
  regions: [],
  settings: null,
  report: null,
  loading: true,
  busy: null,
  error: null,
  toast: null,

  init: async () => {
    set({ loading: true, error: null });
    try {
      const [status, audit, regions, settings] = await Promise.all([
        ipc.getSystemStatus(),
        ipc.getAuditLog(60),
        ipc.getRegions(),
        ipc.getSettings(),
      ]);
      set({ status, audit, regions, settings, loading: false });
    } catch (error) {
      set({ loading: false, error: describe(error) });
    }
  },

  refreshStatus: async () => {
    try {
      const status = await ipc.getSystemStatus();
      set({ status });
    } catch (error) {
      set({ error: describe(error) });
    }
  },

  refreshAudit: async () => {
    try {
      const audit = await ipc.getAuditLog(60);
      set({ audit });
    } catch (error) {
      set({ error: describe(error) });
    }
  },

  arm: async () => {
    const sound = useUiStore.getState().sound;
    set({ busy: "arm", error: null });
    try {
      await ipc.setShield(true);
      const [status, audit] = await Promise.all([ipc.getSystemStatus(), ipc.getAuditLog(60)]);
      set({ status, audit, busy: null });
      playLock(sound);
      const toast: Toast = {
        id: `toast-${(toastCounter += 1)}`,
        tone: "success",
        title: "Demo shield armed.",
        body: "Simulated only — no tunnel was established. Feature 1 makes this real.",
        actionLabel: "Undo",
        onAction: () => {
          void get().disarm(true);
        },
      };
      set({ toast });
    } catch (error) {
      set({ busy: null, error: describe(error) });
    }
  },

  disarm: async (quiet = false) => {
    const sound = useUiStore.getState().sound;
    set({ busy: "disarm", error: null });
    try {
      await ipc.setShield(false);
      const [status, audit] = await Promise.all([ipc.getSystemStatus(), ipc.getAuditLog(60)]);
      set({ status, audit, busy: null });
      if (!quiet) playClickSafe(sound);
      set({
        toast: {
          id: `toast-${(toastCounter += 1)}`,
          tone: "info",
          title: quiet ? "Change reverted." : "Shield returned to standby.",
        },
      });
    } catch (error) {
      set({ busy: null, error: describe(error) });
    }
  },

  verify: async () => {
    set({ busy: "verify", error: null });
    try {
      const report = await ipc.runLeakCheck();
      const audit = await ipc.getAuditLog(60);
      set({ report, audit, busy: null });
    } catch (error) {
      set({ busy: null, error: describe(error) });
    }
  },

  setRegion: async (code: string) => {
    const sound = useUiStore.getState().sound;
    set({ busy: "region", error: null });
    try {
      const current = get().settings;
      if (!current) {
        set({
          busy: null,
          error: { message: "Settings are still loading.", remediation: "Try again in a moment." },
        });
        return;
      }
      const settings = await ipc.updateSettings({ ...current, targetRegion: code });
      const [status, audit] = await Promise.all([ipc.getSystemStatus(), ipc.getAuditLog(60)]);
      set({ settings, status, audit, busy: null });
      playTune(sound);
      set({
        toast: {
          id: `toast-${(toastCounter += 1)}`,
          tone: "info",
          title: `Exit region set to ${code.toUpperCase()}.`,
          body: "Offsets update immediately. Nothing was routed.",
        },
      });
    } catch (error) {
      set({ busy: null, error: describe(error) });
    }
  },

  dismissToast: () => set({ toast: null }),
  clearError: () => set({ error: null }),
}));

function playClickSafe(enabled: boolean): void {
  if (enabled) playLock(true);
}
