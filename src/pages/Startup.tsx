import { Clock, Package, Power, PowerOff, Shield, Cog, AppWindow } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Alert, Badge, Card, cn, IconChip, Loading, Stat, Switch } from "../components/ui";
import { api, type StartupEntry } from "../lib/api";
import { useStore, useT } from "../lib/store";

const control = "field";

export default function Startup() {
  const t = useT();
  const server = useStore((s) => s.server);
  const fail = useStore((s) => s.fail);
  const [entries, setEntries] = useState<StartupEntry[]>();
  const [search, setSearch] = useState("");
  const [source, setSource] = useState("");
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(() => api.listStartup().then(setEntries).catch(fail), [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  async function change(entry: StartupEntry, enabled: boolean) {
    setBusy(true);
    try {
      await api.setStartup(entry.id, enabled);
    } catch (error) {
      if (String(error) !== "cancelled") fail(error);
    }
    await refresh(); // show what Windows really has now
    setBusy(false);
  }

  if (!entries) return <Loading label={t("loading")} />;

  const sourceName = (id: string) => t(`startup.source.${id}` as "startup.source.task");
  const sources = [...new Set(entries.map((e) => e.source))];
  const needle = search.trim().toLowerCase();
  const shown = entries.filter((e) => (!source || e.source === source)
    && (!needle || `${e.name} ${e.publisher ?? ""} ${e.command}`.toLowerCase().includes(needle)));

  return (
    <div className="flex flex-col gap-2">
      <div className="grid gap-3 sm:grid-cols-3">
        <Stat icon={Power} tone="good" label={t("startup.starting")} value={entries.filter((e) => e.enabled).length} />
        <Stat icon={PowerOff} tone="neutral" label={t("startup.stopped")} value={entries.filter((e) => !e.enabled).length} />
        <Stat icon={Shield} tone="info" label={t("startup.guarded")} value={entries.filter((e) => e.protected).length} />
      </div>
      {server && <Alert tone="warn">{t("server.careful")}</Alert>}
      <Alert>{t("startup.intro")} {t("startup.serviceHint")}</Alert>
      <div className="flex flex-wrap gap-2">
        <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("startup.search")} aria-label={t("startup.search")}
          className={cn(control, "min-w-56 flex-1")} />
        <select value={source} onChange={(e) => setSource(e.target.value)} className={control} aria-label={t("startup.allSources")}>
          <option value="">{t("startup.allSources")}</option>
          {sources.map((id) => <option key={id} value={id}>{sourceName(id)}</option>)}
        </select>
      </div>
      {shown.length === 0 && <p>{t("startup.empty")}</p>}
      {shown.map((entry) => (
        <Card key={entry.id} className={cn("flex items-center gap-4 !p-4", !entry.enabled && "bg-surface-2")}>
          <IconChip icon={entry.source === "service" ? Cog : entry.source === "task" ? Clock : entry.source === "storeTask" ? Package : AppWindow}
            tone={entry.enabled ? "accent" : "neutral"} />
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <span className="truncate font-semibold">{entry.name}</span>
              <Badge tone={entry.class === "essential" ? "info" : entry.class === "optional" ? "good" : "neutral"} icon={false}>{t(`startup.${entry.class}`)}</Badge>
              {entry.missing && <Badge tone="warn">{t("startup.missing")}</Badge>}
              {entry.protected && <Badge tone="info" icon={Shield}>{t("startup.protected")}</Badge>}
              {entry.requiresAdmin && entry.toggleable && <Badge tone="info">{t("badge.admin")}</Badge>}
              {entry.scheduled && <Badge>{t("startup.scheduled")}</Badge>}
            </div>
            <div className="text-muted">{[entry.publisher, sourceName(entry.source)].filter(Boolean).join(" · ")}</div>
            {entry.source !== "storeTask" && <div className="truncate text-xs text-muted" title={entry.command}>{entry.command}</div>}
            {!entry.protected && !entry.toggleable && <div className="text-xs text-muted">{t("startup.once")}</div>}
          </div>
          <Switch label={entry.name} on={t("startup.on")} off={t("startup.off")} checked={entry.enabled} disabled={!entry.toggleable || busy}
            onChange={(value) => change(entry, value)} />
        </Card>
      ))}
    </div>
  );
}
