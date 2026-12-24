// Runs the checks one after another and keeps the result while the program is open.
import { create } from "zustand";
import { api } from "./api";
import type { Readings } from "./analysis";

const checks = {
  disks: async (): Promise<Readings> => ({ disks: await api.diskHealth() }),
  system: async (): Promise<Readings> => {
    const [system, maintenance, metrics] = await Promise.all([api.systemInfo(), api.maintenanceStatus(), api.metrics()]);
    return { system, maintenance, metrics };
  },
  startup: async (): Promise<Readings> => ({ startup: await api.listStartup() }),
  apps: async (): Promise<Readings> => ({ apps: (await api.listApps()).apps }),
  privacy: async (): Promise<Readings> => ({ privacy: await api.listPrivacy() }),
  services: async (): Promise<Readings> => ({ services: await api.listServices() }),
  drivers: async (): Promise<Readings> => ({ drivers: await api.listDrivers() }),
  changes: async (): Promise<Readings> => ({ changes: await api.changes() }),
  events: async (): Promise<Readings> => {
    const [errors, updates] = await Promise.all([api.recurringErrors(), api.updateHistory()]);
    return { errors, updates };
  },
  // Last because it is the slowest. It only measures: Cleanup's own preview is left alone.
  cleanup: async (): Promise<Readings> => ({ cleanup: await api.estimateCleanup() }),
};

export type Check = keyof typeof checks;
export const checkNames = Object.keys(checks) as Check[];

interface State {
  running: Check | null;
  done: number;
  readings: Readings | null;
  failed: Check[];
  finished: number | null;
  cancelled: boolean;
  run: () => Promise<void>;
  cancel: () => void;
}

export const useAnalysis = create<State>((set, get) => ({
  running: null,
  done: 0,
  readings: null,
  failed: [],
  finished: null,
  cancelled: false,
  run: async () => {
    if (get().running) return;
    let readings: Readings = {};
    const failed: Check[] = [];
    set({ readings: null, failed: [], finished: null, cancelled: false, done: 0 });
    for (const [index, name] of checkNames.entries()) {
      if (get().cancelled) break;
      set({ running: name, done: index });
      try {
        readings = { ...readings, ...(await checks[name]()) };
      } catch {
        if (!get().cancelled) failed.push(name);
      }
    }
    set(get().cancelled ? { running: null } : { running: null, readings, failed, finished: Date.now() });
  },
  cancel: () => {
    set({ cancelled: true });
    // Only the file measurement takes long enough to need stopping.
    if (get().running === "cleanup") api.cancel().catch(() => {});
  },
}));
