import { useCallback, useEffect, useState } from "react";
import { Card, cn, Switch } from "../components/ui";
import { api, type StartupEntry } from "../lib/api";
import { useStore, useT } from "../lib/store";

const control = "rounded-md border border-border bg-surface px-2 py-1.5";

export default function Startup() {
  const t = useT();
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

  if (!entries) return <p className="text-muted">{t("loading")}</p>;

  const sourceName = (id: string) => t(`startup.source.${id}` as "startup.source.task");
  const sources = [...new Set(entries.map((e) => e.source))];
  const needle = search.trim().toLowerCase();
  const shown = entries.filter((e) => (!source || e.source === source)
    && (!needle || `${e.name} ${e.publisher ?? ""} ${e.command}`.toLowerCase().includes(needle)));

  return (
    <div className="flex flex-col gap-2">
      <p className="text-muted">{t("startup.intro")} {t("startup.serviceHint")}</p>
      <div className="flex flex-wrap gap-2">
        <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("startup.search")} aria-label={t("startup.search")}
          className={cn(control, "min-w-56 flex-1")} />
        <select value={source} onChange={(e) => setSource(e.target.value)} className={control} aria-label={t("startup.allSources")}>
          <option value="">{t("startup.allSources")}</option>
          {sources.map((id) => <option key={id} value={id}>{sourceName(id)}</option>)}
        </select>
      </div>
      {shown.length === 0 && <p>{t("startup.empty")}</p>}
      {shown.map((entry) => {
        const notes = [
          entry.protected && t("startup.protected"),
          !entry.protected && !entry.toggleable && t("startup.once"),
          entry.requiresAdmin && entry.toggleable && t("startup.admin"),
          entry.scheduled && t("startup.scheduled"),
        ].filter(Boolean).join(" · ");
        return (
          <Card key={entry.id} className="flex items-center gap-3">
            <div className="min-w-0 flex-1">
              <div className="truncate font-semibold">{entry.name}</div>
              <div className="text-muted">
                {[entry.publisher, sourceName(entry.source), t(`startup.${entry.class}`)].filter(Boolean).join(" · ")}
              </div>
              {entry.source !== "storeTask" && <div className="truncate text-xs text-muted" title={entry.command}>{entry.command}</div>}
              {entry.missing && <div className="text-amber-500">{t("startup.missing")}</div>}
              {notes && <div className="text-xs text-muted">{notes}</div>}
            </div>
            <Switch label={entry.name} checked={entry.enabled} disabled={!entry.toggleable || busy}
              onChange={(value) => change(entry, value)} />
          </Card>
        );
      })}
    </div>
  );
}
