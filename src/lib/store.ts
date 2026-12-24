import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback } from "react";
import { create } from "zustand";
import { api, type Settings } from "./api";
import { translate, type Key } from "./i18n";

export type Page = "home" | "analysis" | "performance" | "processes" | "cleanup" | "storage" | "startup" | "apps" | "privacy" | "services" | "profiles" | "maintenance" | "personalize" | "launcher" | "keyboard" | "changes" | "history" | "settings";

interface State {
  page: Page;
  settings: Settings;
  /** Windows Server: some client features are absent and changes need more care. */
  server: boolean;
  error: string | null;
  /** The tab a page should open on, when something links to one. */
  tab: string | null;
  go: (page: Page, tab?: string) => void;
  fail: (error: unknown) => void;
  load: () => Promise<void>;
  update: (change: Partial<Settings>) => Promise<void>;
}

const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

function applyTheme(settings: Settings) {
  const dark = settings.theme === "dark" || (settings.theme === "system" && darkQuery.matches);
  document.documentElement.classList.toggle("dark", dark);
  document.documentElement.lang = settings.language;
}

export const useStore = create<State>((set, get) => ({
  page: "home",
  settings: { language: navigator.language.startsWith("es") ? "es" : "en", theme: "system", refreshSeconds: 2, alerts: false },
  error: null,
  server: false,
  tab: null,
  go: (page, tab) => set({ page, tab: tab ?? null, error: null }),
  fail: (error) => set({ error: String(error) }),
  load: async () => {
    api.systemInfo().then((info) => set({ server: info.server })).catch(() => {});
    const settings = await api.getSettings();
    set({ settings });
    applyTheme(settings);
    await getCurrentWindow().setTheme(settings.theme === "system" ? null : settings.theme);
  },
  update: async (change) => {
    const settings = { ...get().settings, ...change };
    set({ settings });
    applyTheme(settings);
    await getCurrentWindow().setTheme(settings.theme === "system" ? null : settings.theme);
    await api.saveSettings(settings);
  },
}));

darkQuery.addEventListener("change", () => applyTheme(useStore.getState().settings));

export function useT() {
  const language = useStore((s) => s.settings.language);
  return useCallback(
    (key: Key, values?: Record<string, string | number>) => translate(language, key, values),
    [language],
  );
}
