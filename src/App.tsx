import { Activity, AppWindow, GitCompare, Cog, Layers, ShieldCheck, HardDrive, History, House, ListTree, Power, ScanSearch, Settings as Gear, Sparkles, Trash2, Wrench, Palette, LayoutGrid, Keyboard as KeyboardIcon, type LucideIcon } from "lucide-react";
import { lazy, Suspense, useEffect, useState } from "react";
import { Alert, cn, IconChip, Loading } from "./components/ui";
import { useStore, useT, type Page } from "./lib/store";
import Cleanup from "./pages/Cleanup";

// Loaded on demand: the dashboard brings the charting library with it.
const Analysis = lazy(() => import("./pages/Analysis"));
const Changes = lazy(() => import("./pages/Changes"));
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

const groups: [string | null, [Page, LucideIcon][]][] = [
  [null, [["home", House], ["analysis", ScanSearch]]],
  ["monitor", [["performance", Activity], ["processes", ListTree]]],
  ["space", [["cleanup", Trash2], ["storage", HardDrive]]],
  ["system", [["startup", Power], ["apps", AppWindow], ["services", Cog], ["maintenance", Wrench]]],
  ["privacy", [["privacy", ShieldCheck], ["profiles", Layers]]],
  ["custom", [["personalize", Palette], ["launcher", LayoutGrid], ["keyboard", KeyboardIcon]]],
  [null, [["changes", GitCompare], ["history", History], ["settings", Gear]]],
];
const icons = Object.fromEntries(groups.flatMap(([, pages]) => pages)) as Record<Page, LucideIcon>;

export default function App() {
  const t = useT();
  const { page, go, load, fail, error } = useStore();

  useEffect(() => { load().catch(fail); }, [load, fail]);
  const [storageOpened, setStorageOpened] = useState(false);
  useEffect(() => { if (page === "storage") setStorageOpened(true); }, [page]);
  const wait = <Loading label={t("loading")} />;

  return (
    <div className="flex h-screen">
      <nav className="flex w-56 shrink-0 flex-col overflow-y-auto border-r border-border bg-surface p-3">
        <div className="mb-2 flex items-center gap-2.5 px-2 py-1 text-lg font-semibold">
          <span className="grid size-8 place-items-center rounded-xl bg-accent text-accent-fg"><Sparkles size={18} /></span> Nítido
        </div>
        {groups.map(([group, pages], index) => (
          <div key={index} className={cn("flex flex-col gap-0.5", index > 0 && "mt-3")}>
            {group && <div className="px-3 pb-0.5 text-[11px] font-semibold uppercase tracking-wider text-muted">{t(`group.${group}` as "group.space")}</div>}
            {index === groups.length - 1 && <div className="mb-2 border-t border-border" />}
            {pages.map(([id, Icon]) => (
              <button
                key={id}
                type="button"
                aria-current={page === id ? "page" : undefined}
                onClick={() => go(id)}
                className={cn("flex items-center gap-3 rounded-lg px-3 py-1.5 text-left transition",
                  page === id ? "bg-accent/12 font-semibold text-accent" : "hover:bg-surface-2")}
              >
                <Icon size={17} /> {t(`nav.${id}`)}
              </button>
            ))}
          </div>
        ))}
      </nav>

      <main className="min-w-0 flex-1 overflow-auto p-6">
        <div className={cn("mx-auto flex flex-col gap-5", page === "processes" ? "max-w-7xl" : "max-w-5xl")}>
          <header className="flex items-center gap-4">
            <IconChip icon={icons[page]} size={20} />
            <div className="min-w-0">
              <h1 className="text-2xl font-semibold leading-tight">{t(`nav.${page}`)}</h1>
              <p className="text-muted">{t(`sub.${page}`)}</p>
            </div>
          </header>
          {error && <Alert tone="bad" role="alert">{t("error", { message: error })}</Alert>}
          {/* Cleanup stays mounted so a running operation and its preview survive navigation. */}
          <div hidden={page !== "cleanup"}><Cleanup /></div>
          {storageOpened && (
            <div hidden={page !== "storage"}>
              <Suspense fallback={wait}><Storage /></Suspense>
            </div>
          )}
          <Suspense fallback={wait}>
            {page === "home" && <Dashboard />}
            {page === "analysis" && <Analysis />}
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
            {page === "changes" && <Changes />}
            {page === "history" && <HistoryPage />}
            {page === "settings" && <SettingsPage />}
          </Suspense>
        </div>
      </main>
    </div>
  );
}
