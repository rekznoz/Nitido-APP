// What the smart analysis recommends, from readings the other pages already use. Pure: it decides
// nothing on the computer and only points to where each thing can be reviewed.
import type { Changes, DiskHealth, Driver, InstalledApp, MaintenanceStatus, Metrics, PrivacyItem, Recurring, ScanResult, Service, StartupEntry, SystemInfo, UpdateResult } from "./api";
import type { Key, Language } from "./i18n";
import { size } from "./format";
import { canClean } from "./selection";
import type { Page } from "./store";

export interface Readings {
  disks?: DiskHealth[]; system?: SystemInfo; maintenance?: MaintenanceStatus; metrics?: Metrics;
  startup?: StartupEntry[]; apps?: InstalledApp[]; privacy?: PrivacyItem[]; services?: Service[];
  drivers?: Driver[]; changes?: Changes; errors?: Recurring[]; updates?: UpdateResult[]; cleanup?: ScanResult;
}

export const areas = ["health", "space", "performance", "apps", "privacy"] as const;
export type Area = (typeof areas)[number];
export const levels = ["important", "recommended", "optional"] as const;
export type Importance = (typeof levels)[number];

export interface Advice {
  id: string; area: Area; level: Importance; title: Key; reason: Key;
  values: Record<string, string | number>; page: Page; tab?: string;
}

const MB = 1024 ** 2;
const GB = 1024 ** 3;

/** A few names, and how many more there are. */
function names(all: string[]) {
  const shown = all.slice(0, 4).join(", ");
  return all.length > 4 ? `${shown} +${all.length - 4}` : shown;
}

export function advise(r: Readings, language: Language): Advice[] {
  const found: Advice[] = [];
  const add = (id: string, area: Area, level: Importance, kind: string, values: Advice["values"], page: Page, tab?: string) =>
    found.push({ id, area, level, title: `an.${kind}` as Key, reason: `an.${kind}.why` as Key, values, page, tab });

  for (const [index, disk] of (r.disks ?? []).entries()) {
    if (disk.verdict !== "risk" && disk.verdict !== "watch") continue;
    const risk = disk.verdict === "risk";
    add(`disk-${index}`, "health", risk ? "important" : "recommended", risk ? "diskRisk" : "diskWatch",
      { disk: [disk.letters.join(" "), disk.name].filter(Boolean).join(" · ") }, "maintenance", "disks");
  }
  if (r.maintenance?.pendingReboot.length) add("reboot", "health", "recommended", "reboot", {}, "maintenance");
  if (r.system && !r.system.server && r.system.build < 22000) add("windows10", "health", "recommended", "windows10", {}, "maintenance", "update");
  const broken = (r.drivers ?? []).filter((d) => d.problem !== 0);
  if (broken.length) add("drivers", "health", "recommended", "drivers", { n: broken.length, names: names(broken.map((d) => d.device)) }, "maintenance", "drivers");
  const critical = (r.errors ?? []).filter((e) => e.critical && e.count > 1);
  if (critical.length) add("errors", "health", "recommended", "errors", { names: names(critical.map((e) => `${e.provider} ${e.event}`)) }, "maintenance", "errors");
  const latest = [...(r.updates ?? [])].sort((a, b) => b.time.localeCompare(a.time))[0];
  if (latest && !latest.ok) add("update", "health", "recommended", "update", { names: latest.message }, "maintenance", "update");

  for (const disk of r.metrics?.disks ?? []) {
    if (!disk.total || (disk.total - disk.free) / disk.total < 0.9) continue;
    add(`full-${disk.mount}`, "space", disk.free < 5 * GB ? "important" : "recommended", "full",
      { disk: disk.mount, free: size(disk.free, language) }, "storage");
  }
  // Only what Cleanup itself would preselect, so the figure is what one click there frees.
  const safe = (r.cleanup?.rules ?? []).filter((rule) => rule.selectedByDefault && canClean(rule)).reduce((sum, rule) => sum + rule.bytes, 0);
  if (safe >= 200 * MB) add("cleanup", "space", "optional", "cleanup", { size: size(safe, language) }, "cleanup");
  const bin = (r.cleanup?.bins ?? []).reduce((sum, b) => sum + b.bytes, 0);
  if (bin >= GB) add("bin", "space", "optional", "bin", { size: size(bin, language) }, "cleanup");

  if (r.metrics && r.metrics.memoryUsed / r.metrics.memoryTotal >= 0.9)
    add("memory", "performance", "recommended", "memory", { names: names(r.metrics.processes.map((p) => p.name)) }, "processes");
  const enabled = (r.startup ?? []).filter((e) => e.enabled);
  const orphans = enabled.filter((e) => e.missing);
  if (orphans.length) add("orphans", "performance", "recommended", "orphans", { n: orphans.length, names: names(orphans.map((e) => e.name)) }, "startup");
  const optional = enabled.filter((e) => e.class === "optional" && e.toggleable && !e.protected && !e.missing);
  // On a server, nothing is suggested as dispensable: it may be part of what the server does.
  if (optional.length && !r.system?.server) add("startup", "performance", "optional", "startup", { n: optional.length, names: names(optional.map((e) => e.name)) }, "startup");
  const lost = (r.services ?? []).filter((s) => s.thirdParty && s.missing);
  if (lost.length) add("services", "performance", "recommended", "services", { n: lost.length, names: names(lost.map((s) => s.display)) }, "services");

  const unfinished = (r.apps ?? []).filter((a) => a.broken);
  if (unfinished.length) add("broken", "apps", "recommended", "broken", { n: unfinished.length, names: names(unfinished.map((a) => a.name)) }, "apps");
  const bloat = (r.apps ?? []).filter((a) => a.removable && a.advice?.level === "conservative");
  if (bloat.length && !r.system?.server) add("bloat", "apps", "optional", "bloat", { n: bloat.length, names: names(bloat.map((a) => a.name)) }, "apps");

  const ads = (r.privacy ?? []).filter((p) => p.category === "ads" && p.compatible && p.private === false);
  if (ads.length) add("ads", "privacy", "optional", "ads", { n: ads.length, names: names(ads.map((p) => p.name[language])) }, "privacy");

  const moved = r.changes?.differences ?? [];
  if (moved.length) add("changes", "health", "optional", "changes", { n: moved.length, names: names(moved.map((d) => d.name[language])) }, "changes");

  return found.sort((a, b) => levels.indexOf(a.level) - levels.indexOf(b.level));
}
