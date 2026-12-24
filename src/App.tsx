import { Activity, AppWindow, Cog, Layers, ShieldCheck, HardDrive, History, House, ListTree, Power, Settings as Gear, Sparkles, Trash2, Wrench, Palette, LayoutGrid, Keyboard as KeyboardIcon } from "lucide-react";
import { lazy, Suspense, useEffect, useState } from "react";
import { cn } from "./components/ui";
import { useStore, useT, type Page } from "./lib/store";
import Cleanup from "./pages/Cleanup";

// Loaded on demand: the dashboard brings the charting library with it.
const Dashboard = lazy(() => import("./pages/Dashboard"));
const Performance = lazy(() => import("./pages/Performance"));
const Processes = lazy(() => import("./pages/Processes"));
const Storage = lazy(() => import("./pages/Storage"));
const Apps = lazy(() => import("./pages/Apps"));
const Privacy = lazy(() => import("./pages/Privacy"));
const Services = lazy(() => import("./pages/Services"));
const Profiles = lazy(() => import("./pages/Profiles"));
const Maintenance = lazy(() => import("./pages/Maintenance"));
const Personalize = lazy(() => import("./pages/Personalize"));
const LauncherSettings = lazy(() => import("./pages/LauncherSettings"));
const Keyboard = lazy(() => import("./pages/Keyboard"));
const Startup = lazy(() => import("./pages/Startup"));
const HistoryPage = lazy(() => import("./pages/History"));
const SettingsPage = lazy(() => import("./pages/Settings"));

const sections: [Page, typeof House][] = [
  ["home", House], ["performance", Activity], ["processes", ListTree], ["cleanup", Trash2], ["storage", HardDrive], ["startup", Power], ["apps", AppWindow], ["privacy", ShieldCheck], ["services", Cog], ["profiles", Layers], ["maintenance", Wrench], ["personalize", Palette], ["launcher", LayoutGrid], ["keyboard", KeyboardIcon], ["history", History], ["settings", Gear],
];

export default function App() {
  const t = useT();
  const { page, go, load, fail, error } = useStore();

  useEffect(() => { load().catch(fail); }, [load, fail]);
  const [storageOpened, setStorageOpened] = useState(false);
  useEffect(() => { if (page === "storage") setStorageOpened(true); }, [page]);

  return (
    <div className="flex h-screen">
      <nav className="flex w-56 shrink-0 flex-col gap-1 border-r border-border p-3">
        <div className="mb-3 flex items-center gap-2 px-2 text-lg font-semibold">
          <Sparkles size={20} className="text-accent" /> Nítido
        </div>
        {sections.map(([id, Icon]) => (
          <button
            key={id}
            type="button"
            aria-current={page === id ? "page" : undefined}
            onClick={() => go(id)}
            className={cn("flex items-center gap-3 rounded-md px-3 py-2 text-left hover:bg-surface",
              page === id && "bg-surface font-semibold text-accent")}
          >
            <Icon size={17} /> {t(`nav.${id}`)}
          </button>
        ))}
      </nav>

      <main className="min-w-0 flex-1 overflow-auto p-6">
        <div className={cn("mx-auto flex flex-col gap-4", page === "processes" ? "max-w-7xl" : "max-w-4xl")}>
          <h1 className="text-2xl font-semibold">{t(`nav.${page}`)}</h1>
          {error && <div role="alert" className="rounded-md border border-red-500/50 bg-red-500/10 p-3">{t("error", { message: error })}</div>}
          {/* Cleanup stays mounted so a running operation and its preview survive navigation. */}
          <div hidden={page !== "cleanup"}><Cleanup /></div>
          {storageOpened && (
            <div hidden={page !== "storage"}>
              <Suspense fallback={<p className="text-muted">{t("loading")}</p>}><Storage /></Suspense>
            </div>
          )}
          <Suspense fallback={<p className="text-muted">{t("loading")}</p>}>
            {page === "home" && <Dashboard />}
            {page === "performance" && <Performance />}
            {page === "processes" && <Processes />}
            {page === "startup" && <Startup />}
            {page === "apps" && <Apps />}
            {page === "privacy" && <Privacy />}
            {page === "services" && <Services />}
            {page === "profiles" && <Profiles />}
            {page === "maintenance" && <Maintenance />}
            {page === "personalize" && <Personalize />}
            {page === "launcher" && <LauncherSettings />}
            {page === "keyboard" && <Keyboard />}
            {page === "history" && <HistoryPage />}
            {page === "settings" && <SettingsPage />}
          </Suspense>
        </div>
      </main>
    </div>
  );
}
