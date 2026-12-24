import { AppWindow, Eraser, ListChecks, PackageX, RefreshCw, FileDown, Shield, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Bars, series } from "../components/chart";
import { Alert, Badge, Button, Card, Checkbox, cn, Dialog, Empty, Loading, Section, Stat, Tabs } from "../components/ui";
import { api, type InstalledApp, type Leftover, type Level, type UninstallOutcome } from "../lib/api";
import { size } from "../lib/format";
import { useStore, useT } from "../lib/store";

const tabs = ["installed", "bloat", "leftovers"] as const;
const levels: Level[] = ["conservative", "balanced", "advanced"];
const control = "field";

export default function Apps() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [list, setList] = useState<{ id: number; apps: InstalledApp[] }>();
  const [tab, setTab] = useState<(typeof tabs)[number]>("installed");
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<"all" | "store" | "classic" | "broken">("all");
  const [sort, setSort] = useState<"sortName" | "sortSize" | "sortDate">("sortName");
  const [chosen, setChosen] = useState(new Set<number>());
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [outcomes, setOutcomes] = useState<UninstallOutcome[]>([]);
  const [leftovers, setLeftovers] = useState<Leftover[]>();
  const [message, setMessage] = useState("");

  const refresh = useCallback(() => {
    setChosen(new Set());
    return api.listApps().then(setList).catch(fail);
  }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);
  useEffect(() => {
    if (tab === "leftovers") api.appLeftovers().then(setLeftovers).catch(fail);
  }, [tab, fail]);

  if (!list) return <Loading label={t("loading")} />;

  // The position in the backend's list is what identifies each application.
  const all = list.apps.map((app, index) => ({ app, index }));
  const needle = search.trim().toLowerCase();
  const installed = all
    .filter(({ app }) => (filter === "all" || (filter === "broken" ? app.broken : (app.origin === "store") === (filter === "store")))
      && (!needle || `${app.name} ${app.publisher}`.toLowerCase().includes(needle)))
    .sort((a, b) => sort === "sortSize" ? (b.app.size ?? 0) - (a.app.size ?? 0)
      : sort === "sortDate" ? (b.app.installed ?? "").localeCompare(a.app.installed ?? "") : 0);
  const suggested = all.filter(({ app }) => app.advice?.level && app.removable);
  const keep = all.filter(({ app }) => app.advice && app.advice.level === null);
  const picked = [...chosen].map((i) => list.apps[i]);

  async function uninstall() {
    setConfirming(false);
    setBusy(true);
    setOutcomes([]);
    try {
      setOutcomes(await api.uninstallApps(list!.id, [...chosen]));
    } catch (error) {
      fail(error);
    }
    await refresh();
    setBusy(false);
  }

  const toggle = (index: number, on: boolean) => setChosen((old) => {
    const next = new Set(old);
    if (on) next.add(index); else next.delete(index);
    return next;
  });

  const row = ({ app, index }: { app: InstalledApp; index: number }) => (
    <div key={index} className="flex items-start gap-3 border-t border-border py-2">
      <Checkbox label={app.name} checked={chosen.has(index)} disabled={!app.removable || busy} onChange={(on) => toggle(index, on)} />
      <div className="min-w-0 flex-1">
        <div className="font-semibold">{app.name}</div>
        <div className="text-muted">{[app.publisher, app.version, app.installed].filter(Boolean).join(" · ")}</div>
        {app.location && <div className="truncate text-xs text-muted" title={app.location}>{app.location}</div>}
        {app.advice && tab === "bloat" && <div>{app.advice.info[language]}</div>}
        <div className="flex flex-wrap gap-1">
          {app.broken && <Badge tone="warn">{t("apps.broken")}</Badge>}
          {app.protected && <Badge tone="info" icon={Shield}>{t("apps.protected")}</Badge>}
        </div>
      </div>
      <span className="shrink-0 tabular-nums text-muted">{app.size === null ? "" : size(app.size, language)}</span>
    </div>
  );

  return (
    <div className="flex flex-col gap-3">
      <div className="grid gap-3 sm:grid-cols-3">
        <Stat icon={AppWindow} label={t("apps.installed")} value={list.apps.length} />
        <Stat icon={PackageX} tone="warn" label={t("apps.bloat")} value={suggested.length} />
        <Stat icon={ListChecks} tone="info" label={t("apps.chosen")} value={chosen.size} />
      </div>
      <Tabs value={tab} onChange={(id) => { setTab(id); setChosen(new Set()); }}
        options={tabs.map((id) => ({ id, label: t(`apps.${id}`), icon: id === "installed" ? AppWindow : id === "bloat" ? PackageX : Eraser }))} />

      {message && <Alert tone="good">{message}</Alert>}
      {outcomes.length > 0 && <Alert>{outcomes.map((o) => <div key={o.name}>{t(`apps.${o.status}`, { name: o.name, error: o.error ?? "" })}</div>)}</Alert>}

      {tab !== "leftovers" && (
        <div className="sticky -top-6 z-10 flex flex-wrap items-center gap-2 bg-bg py-2">
          <Button variant="primary" disabled={busy || chosen.size === 0} onClick={() => setConfirming(true)}><Trash2 size={15} />{t("apps.uninstall", { n: chosen.size })}</Button>
          <Button disabled={busy} onClick={refresh}><RefreshCw size={15} />{t("apps.refresh")}</Button>
          <Button onClick={() => api.exportApps().then((path) => setMessage(t("store.exported", { path }))).catch(fail)}><FileDown size={15} />{t("apps.export")}</Button>
          <span aria-live="polite" className="ml-auto text-muted">{busy ? t("apps.working") : t("apps.count", { n: list.apps.length })}</span>
        </div>
      )}

      {tab === "installed" && (
        <>
          <div className="flex flex-wrap gap-2">
            <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("apps.search")} aria-label={t("apps.search")}
              className={cn(control, "min-w-56 flex-1")} />
            <select value={filter} onChange={(e) => setFilter(e.target.value as typeof filter)} className={control} aria-label={t("apps.all")}>
              {(["all", "store", "classic", "broken"] as const).map((id) => <option key={id} value={id}>{t(`apps.${id}`)}</option>)}
            </select>
            <select value={sort} onChange={(e) => setSort(e.target.value as typeof sort)} className={control} aria-label={t("apps.sort")}>
              {(["sortName", "sortSize", "sortDate"] as const).map((id) => <option key={id} value={id}>{t(`apps.${id}`)}</option>)}
            </select>
          </div>
          {!needle && filter === "all" && (
            <Section icon={ListChecks} title={t("apps.biggest")}>
              <Bars color={series[0]} format={(v) => size(v, language)}
                items={all.filter(({ app }) => app.size).sort((a, b) => b.app.size! - a.app.size!).slice(0, 8).map(({ app }) => ({ name: app.name, value: app.size! }))} />
            </Section>
          )}
          <Card>{installed.map(row)}</Card>
        </>
      )}

      {tab === "bloat" && (
        <>
          <p className="text-muted">{t("apps.bloatIntro")}</p>
          <div className="flex flex-wrap items-center gap-2">
            <span>{t("apps.profile")}:</span>
            {levels.map((level, rank) => (
              <Button key={level} disabled={busy}
                onClick={() => setChosen(new Set(suggested.filter(({ app }) => levels.indexOf(app.advice!.level!) <= rank).map((e) => e.index)))}>
                {t(`apps.${level}`)}
              </Button>
            ))}
          </div>
          {levels.map((level) => {
            const rows = suggested.filter(({ app }) => app.advice!.level === level);
            return rows.length ? <Card key={level}><h3 className="mb-1 font-semibold">{t(`apps.${level}`)}</h3>{rows.map(row)}</Card> : null;
          })}
          {suggested.length === 0 && <p className="text-muted">{t("apps.noBloat")}</p>}
          {keep.length > 0 && (
            <Card>
              <h3 className="mb-1 font-semibold">{t("apps.keep")}</h3>
              {keep.map(({ app, index }) => (
                <div key={index} className="border-t border-border py-1.5"><div>{app.name}</div><div className="text-muted">{app.advice!.info[language]}</div></div>
              ))}
            </Card>
          )}
        </>
      )}

      {tab === "leftovers" && (
        <>
          <p className="text-muted">{t("apps.leftoversIntro")}</p>
          {leftovers?.length === 0 && <Empty icon={Eraser}>{t("apps.noLeftovers")}</Empty>}
          {leftovers?.map((left, app) => (
            <Card key={left.name}>
              <h3 className="mb-1 font-semibold">{left.name}</h3>
              {left.folders.map((folder, index) => (
                <div key={folder} className="flex items-center gap-2 border-t border-border py-1.5">
                  <span className="min-w-0 flex-1 break-all">{folder}</span>
                  <Button variant="link" onClick={() => api.revealLeftover(app, index).catch(fail)}>{t("store.open")}</Button>
                </div>
              ))}
              {left.keys.map((key) => <div key={key} className="border-t border-border py-1.5 text-muted">HKEY_CURRENT_USER\{key}</div>)}
            </Card>
          ))}
        </>
      )}

      <Dialog open={confirming} onClose={() => setConfirming(false)} title={t("apps.confirmTitle", { n: chosen.size })}>
        <p>{t("apps.confirm")}</p>
        <div className="min-h-0 overflow-auto">
          {picked.map((app) => (
            <div key={app.id} className="border-t border-border py-1">
              <div className="font-semibold">{app.name}</div>
              {app.advice && <div className="text-muted">{app.advice.info[language]}</div>}
            </div>
          ))}
        </div>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setConfirming(false)}>{t("clean.cancel")}</Button>
          <Button variant="primary" onClick={uninstall}>{t("apps.uninstall", { n: chosen.size })}</Button>
        </div>
      </Dialog>
    </div>
  );
}
