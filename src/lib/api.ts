// Typed wrappers for the Rust commands.
import { invoke } from "@tauri-apps/api/core";
import type { Language } from "./i18n";

export type Theme = "system" | "light" | "dark";
export interface Settings { language: Language; theme: Theme; refreshSeconds: number; alerts: boolean }
export type Localized = Record<Language, string>;

export interface SystemInfo {
  host: string; windows: string; edition: string; build: number; cpu: string; cores: number;
  gpus: string[]; rebootPending: boolean; elevated: boolean; server: boolean;
}
export interface Disk { mount: string; total: number; free: number }
export interface ProcessInfo { pid: number; name: string; cpu: number; memory: number }
export interface Metrics {
  cpu: number; perCore: number[]; memoryTotal: number; memoryUsed: number; swapTotal: number;
  swapUsed: number; uptime: number; download: number; upload: number; battery: number | null;
  disks: Disk[]; processes: ProcessInfo[];
}

export interface RuleResult {
  id: string; category: "system" | "graphics" | "browsers" | "apps" | "developer";
  name: Localized; info: Localized; source: string; risk: "low" | "medium";
  selectedByDefault: boolean; needsAdmin: boolean; blockedBy: string | null;
  folders: string[]; files: number; bytes: number;
}
export interface Bin { drive: string; bytes: number; items: number }
export interface ScanResult { id: number; rules: RuleResult[]; bins: Bin[] }
export interface FoundFile { index: number; path: string; size: number }
export interface Report { deleted: number; bytes: number; skipped: number }
export interface Selection { ruleId: string; excluded: number[] }

export interface StartupEntry {
  id: string; name: string; command: string; source: string; enabled: boolean;
  requiresAdmin: boolean; protected: boolean; toggleable: boolean;
  publisher: string | null; missing: boolean; class: "essential" | "optional" | "unknown"; scheduled: boolean;
}
export interface Operation {
  id: number; time: number; kind: "clean" | "bin" | "startup" | "process" | "tuning" | "recycle" | "uninstall" | "privacy" | "service" | "power" | "maintenance" | "keymap"; target: string; detail: string;
  files: number; bytes: number; skipped: number; reversible: boolean; reverted: boolean;
}

export interface Gpu {
  name: string; usage: number | null; dedicatedUsed: number | null; dedicatedTotal: number;
  sharedUsed: number | null; sharedTotal: number; temperature: number | null;
  clock: number | null; memoryClock: number | null;
}
export interface Performance {
  cpu: { total: number; perCore: number[]; mhz: number | null };
  memory: {
    total: number; used: number; available: number; committed: number; commitLimit: number;
    cached: number; swapTotal: number; swapUsed: number;
  };
  gpus: Gpu[];
  disks: { name: string; read: number; write: number; active: number; latencyMs: number }[];
  network: { name: string; download: number; upload: number }[];
}
export interface Connection {
  pid: number; name: string; protocol: "TCP" | "UDP"; local: string; remote: string | null; state: string;
}
export interface ProcessRow {
  pid: number; parent: number | null; created: string; name: string; path: string | null;
  company: string | null; cpu: number; memory: number; read: number; write: number;
  gpu: number | null; gpuMemory: number; connections: number;
  kind: "critical" | "system" | "user"; protected: boolean; heavy: boolean;
}
export type Priority = "idle" | "belowNormal" | "normal" | "aboveNormal" | "high";
export interface ProcessDetails {
  path: string | null; command: string; company: string | null; description: string | null;
  version: string | null;
  signature: { status: "valid" | "unsigned" | "invalid" | "unknown"; signer: string | null; catalog: boolean };
  priority: Priority | null; affinity: string | null; processors: number;
}

export interface StorageRoot { label: string; path: string }
export interface StorageEntry {
  id: number; name: string; path: string; size: number; modified: number; files: number;
  online: boolean; removable: boolean;
}
export interface Slice { key: string; bytes: number; files: number }
export interface StorageSummary {
  id: number; size: number; files: number; unreadable: number; categories: Slice[]; extensions: Slice[];
  applications: StorageEntry[];
  dependencies: (StorageEntry & { kind: string; idleDays: number | null })[];
}
export interface FolderContents { trail: [number, string][]; folders: StorageEntry[]; files: StorageEntry[] }
export interface DuplicateGroup { size: number; files: StorageEntry[] }
export type StorageList = "large" | "old" | "emptyFiles" | "emptyFolders";

export type Level = "conservative" | "balanced" | "advanced";
export interface InstalledApp {
  id: string; name: string; publisher: string; version: string; size: number | null;
  location: string | null; installed: string | null; origin: "user" | "machine" | "machine32" | "store";
  msi: boolean; protected: boolean; removable: boolean; broken: boolean;
  advice: { level: Level | null; category: string; info: { es: string; en: string } } | null;
}
export interface UninstallOutcome { name: string; status: "removed" | "stillInstalled" | "failed"; error: string | null }
export interface Leftover { name: string; folders: string[]; keys: string[] }

export type Change =
  | { privacy: { id: string; private: boolean } }
  | { service: { name: string; start: number } }
  | { power: { scheme: string } };
type Text = { es: string; en: string };
export interface PrivacyItem {
  id: string; category: string; name: Text; applied: Text; normal: Text; description: Text; affects: Text; effect: Text; source: Text;
  risk: "low" | "medium"; restart: boolean; compatible: boolean; needsAdmin: boolean; private: boolean | null; method: string[];
}
export interface Service {
  name: string; display: string; description: string; command: string; start: number; running: boolean;
  depends: string[]; dependents: string[]; thirdParty: boolean; missing: boolean; protected: boolean; changeable: boolean;
  rule: { suggested: "manual" | "disabled"; info: Text; effect: Text } | null;
}
export interface PowerScheme { id: string; name: string; active: boolean }
export interface Difference { kind: "startup" | "service" | "setting"; name: Text; before: Text | null; after: Text | null }
export interface Changes { taken: number | null; differences: Difference[] }
export interface Profile { id: string; name: Text; info: Text; changes: Change[] }
export interface ProfileView { profile: Profile; custom: boolean; pending: Change[] }
export interface ChangeOutcome { change: Change; ok: boolean; error: string | null }

export type Repair =
  | "sfcVerify" | "sfcScan" | "dismScan" | "dismRestore" | "restorePoint"
  | { checkDisk: { drive: string } } | { optimize: { drive: string } };
export interface MaintenanceStatus { pendingReboot: ("servicing" | "update" | "files")[]; volumes: { drive: string; file_system: string }[]; hasBattery: boolean }
export interface DiskHealth {
  name: string; bus: "sata" | "nvme" | "usb" | "other"; media: "ssd" | "hdd" | "unknown"; bytes: number; letters: string[];
  verdict: "good" | "watch" | "risk" | "unknown"; temperature: number | null; hours: number | null; powerCycles: number | null; lifeLeft: number | null;
  findings: { code: "predicted" | "pending" | "uncorrectable" | "reallocated" | "cable" | "parking" | "critical" | "spare" | "media" | "worn"; count: number; serious: boolean }[];
  attributes: { id: number; value: number; worst: number; raw: number }[];
}
export interface Driver { device: string; vendor: string; version: string; date: string; signed: boolean; problem: number }
export interface Recurring { log: string; provider: string; event: number; critical: boolean; count: number; last: string; message: string }
export interface UpdateResult { ok: boolean; time: string; message: string }
export interface Network { adapters: { name: string; addresses: string; gateway: string; dns: string; gateway_ms: number | null }[]; resolves: boolean; connects: boolean }

export interface Layout { order: string[]; hidden: string[]; favorites: string[]; folders: Record<string, string> }
export interface LauncherConfig {
  enabled: boolean; hotkey: string; columns: number; rows: number; iconSize: number; labels: boolean;
  background: "dark" | "light" | "blue" | "green" | "purple"; layout: Layout;
}
export interface LauncherApp { id: string; name: string }
export type KeyAction = "volumeUp" | "volumeDown" | "mute" | "playPause" | "next" | "previous" | "stop" | "launcher" | { openApp: string };
export interface KeyBinding { keys: string; action: KeyAction }
export interface KeyboardConfig { enabled: boolean; profiles: { name: string; bindings: KeyBinding[] }[]; active: number; excluded: string[] }
export interface KeyboardView { config: KeyboardConfig; failed: string[]; keys: [string, number][]; mapping: [number, number][] | null }

export const api = {
  launcherConfig: () => invoke<{ config: LauncherConfig; startWithWindows: boolean; failed: string[] }>("launcher_config"),
  saveLauncher: (config: LauncherConfig) => invoke<void>("save_launcher", { config }),
  saveLayout: (layout: Layout) => invoke<void>("save_layout", { layout }),
  setStartWithWindows: (enabled: boolean) => invoke<void>("set_start_with_windows", { enabled }),
  launcherApps: () => invoke<LauncherApp[]>("launcher_apps"),
  launcherIcons: (ids: string[]) => invoke<Record<string, string | null>>("launcher_icons", { ids }),
  launch: (id: string) => invoke<void>("launcher_launch", { id }),
  closeLauncher: () => invoke<void>("close_launcher"),
  openLauncher: () => invoke<void>("open_launcher"),
  keyboardConfig: () => invoke<KeyboardView>("keyboard_config"),
  saveKeyboard: (config: KeyboardConfig) => invoke<void>("save_keyboard", { config }),
  setKeymap: (mapping: [number, number][] | null) => invoke<void>("set_keymap", { mapping }),
  maintenanceStatus: () => invoke<MaintenanceStatus>("maintenance_status"),
  diskHealth: () => invoke<DiskHealth[]>("disk_health"),
  listDrivers: () => invoke<Driver[]>("list_drivers"),
  recurringErrors: () => invoke<Recurring[]>("recurring_errors"),
  updateHistory: () => invoke<UpdateResult[]>("update_history"),
  networkDiagnosis: () => invoke<Network>("network_diagnosis"),
  flushDns: () => invoke<void>("flush_dns"),
  runRepair: (repair: Repair) => invoke<number>("run_repair", { repair }),
  batteryHealth: () => invoke<{ design: number; full: number; cycles: number | null }>("battery_health"),
  testAlert: () => invoke<void>("test_alert"),
  startWithWindows: () => invoke<boolean>("start_with_windows"),
  changes: () => invoke<Changes>("changes"),
  saveReference: () => invoke<void>("save_reference"),
  listPrivacy: () => invoke<PrivacyItem[]>("list_privacy"),
  listServices: () => invoke<Service[]>("list_services"),
  powerSchemes: () => invoke<PowerScheme[]>("power_schemes"),
  applyChanges: (changes: Change[]) => invoke<ChangeOutcome[]>("apply_changes", { changes }),
  listProfiles: () => invoke<ProfileView[]>("list_profiles"),
  saveProfile: (profile: Profile) => invoke<void>("save_profile", { profile }),
  deleteProfile: (id: string) => invoke<void>("delete_profile", { id }),
  listApps: () => invoke<{ id: number; apps: InstalledApp[] }>("list_apps"),
  uninstallApps: (list: number, apps: number[]) => invoke<UninstallOutcome[]>("uninstall_apps", { list, apps }),
  reinstallApp: (operation: number) => invoke<"registered" | "store">("reinstall_app", { operation }),
  appLeftovers: () => invoke<Leftover[]>("app_leftovers"),
  revealLeftover: (app: number, folder: number) => invoke<void>("reveal_leftover", { app, folder }),
  exportApps: () => invoke<string>("export_apps"),
  storageRoots: () => invoke<StorageRoot[]>("storage_roots"),
  analyzeStorage: (root: number) => invoke<StorageSummary>("analyze_storage", { root }),
  storageFolder: (id: number, folder: number) => invoke<FolderContents>("storage_folder", { id, folder }),
  storageList: (id: number, list: StorageList, category: string | null) =>
    invoke<StorageEntry[]>("storage_list", { id, list, category }),
  findDuplicates: (id: number) => invoke<DuplicateGroup[]>("find_duplicates", { id }),
  recycleItems: (id: number, files: number[], folders: number[]) =>
    invoke<{ files: number; bytes: number; skipped: number }>("recycle_items", { id, files, folders }),
  revealItem: (id: number, folder: boolean, item: number) => invoke<void>("reveal_item", { id, folder, item }),
  excludeFolder: (id: number, folder: number) => invoke<void>("exclude_folder", { id, folder }),
  exclusions: () => invoke<string[]>("exclusions"),
  removeExclusion: (path: string) => invoke<void>("remove_exclusion", { path }),
  exportStorage: (id: number) => invoke<string>("export_storage", { id }),
  openWindowsTool: (tool: "storage" | "cleanmgr" | "restore" | "protection" | "update" | "troubleshoot" | "defaultApps" | "desktops" | "effects" | "notifications") => invoke<void>("open_windows_tool", { tool }),
  performance: () => invoke<Performance>("performance"),
  connections: () => invoke<Connection[]>("connections"),
  processes: () => invoke<ProcessRow[]>("processes"),
  processDetails: (pid: number, created: string) => invoke<ProcessDetails>("process_details", { pid, created }),
  endProcess: (pid: number, created: string, tree: boolean) =>
    invoke<{ ended: number; refused: number }>("end_process", { pid, created, tree }),
  tuneProcess: (pid: number, created: string, priority: Priority | null, affinity: string | null) =>
    invoke<void>("tune_process", { pid, created, priority, affinity }),
  openProcessLocation: (pid: number, created: string) => invoke<void>("open_process_location", { pid, created }),
  systemInfo: () => invoke<SystemInfo>("system_info"),
  metrics: () => invoke<Metrics>("metrics"),
  scan: () => invoke<ScanResult>("scan", { keep: true }),
  estimateCleanup: () => invoke<ScanResult>("scan", { keep: false }),
  scanFiles: (scanId: number, ruleId: string, offset: number, limit: number) =>
    invoke<FoundFile[]>("scan_files", { scanId, ruleId, offset, limit }),
  clean: (scanId: number, selection: Selection[], drives: string[], dryRun: boolean) =>
    invoke<Report>("clean", { scanId, selection, drives, dryRun }),
  cancel: () => invoke<void>("cancel"),
  listStartup: () => invoke<StartupEntry[]>("list_startup"),
  setStartup: (id: string, enabled: boolean) => invoke<void>("set_startup", { id, enabled }),
  history: () => invoke<Operation[]>("history"),
  revert: (id: number) => invoke<void>("revert", { id }),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
};
