import { useCallback, useEffect, useState } from "react";
import { ApplyDialog, startName, useDescribe } from "../components/changes";
import { Card, cn } from "../components/ui";
import { api, type Change, type Service } from "../lib/api";
import { useStore, useT } from "../lib/store";

const control = "rounded-md border border-border bg-surface px-2 py-1.5";

export default function Services() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [services, setServices] = useState<Service[]>();
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<"changeable" | "third" | "orphan" | "all">("changeable");
  const [changes, setChanges] = useState<Change[] | null>(null);
  const describe = useDescribe([], services ?? [], []);

  const refresh = useCallback(() => { api.listServices().then(setServices).catch(fail); }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  if (!services) return <p className="text-muted">{t("loading")}</p>;

  const needle = search.trim().toLowerCase();
  const shown = services.filter((s) => (filter === "all" || (filter === "changeable" ? s.changeable : filter === "third" ? s.thirdParty : s.missing))
    && (!needle || `${s.display} ${s.name} ${s.description}`.toLowerCase().includes(needle)));

  return (
    <div className="flex flex-col gap-2">
      <p className="text-muted">{t("svc.intro")}</p>
      <div className="flex flex-wrap gap-2">
        <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("svc.search")} aria-label={t("svc.search")} className={cn(control, "min-w-56 flex-1")} />
        <select value={filter} onChange={(e) => setFilter(e.target.value as typeof filter)} className={control} aria-label={t("svc.filter")}>
          {(["changeable", "third", "orphan", "all"] as const).map((id) => <option key={id} value={id}>{t(`svc.${id}`)}</option>)}
        </select>
      </div>
      {shown.length === 0 && <p>{t("svc.empty")}</p>}
      {shown.map((service) => (
        <Card key={service.name} className="flex items-start gap-3">
          <div className="min-w-0 flex-1">
            <div className="font-semibold">{service.display}</div>
            <div className="text-muted">
              {[service.name, t(service.running ? "svc.running" : "svc.stopped"), service.thirdParty ? t("svc.third") : "Windows", service.protected && t("startup.protected")].filter(Boolean).join(" · ")}
            </div>
            {service.rule && <div>{service.rule.info[language]} {t("svc.suggested")}: {t(service.rule.suggested === "manual" ? "svc.manual" : "svc.disabled")}. {service.rule.effect[language]}</div>}
            {service.missing && <div className="text-amber-500">{t("startup.missing")}</div>}
            <details className="text-xs text-muted">
              <summary className="cursor-pointer">{t("privacy.details")}</summary>
              {service.description && <div>{service.description}</div>}
              <div className="break-all">{service.command}</div>
              {service.depends.length > 0 && <div>{t("svc.depends")}: {service.depends.join(", ")}</div>}
              {service.dependents.length > 0 && <div>{t("svc.dependents")}: {service.dependents.join(", ")}</div>}
            </details>
          </div>
          {service.changeable ? (
            <select value={service.start} className={control} aria-label={`${t("svc.startType")}: ${service.display}`}
              onChange={(e) => setChanges([{ service: { name: service.name, start: Number(e.target.value) } }])}>
              {[2, 3, 4].map((start) => <option key={start} value={start}>{t(startName(start))}</option>)}
            </select>
          ) : <span className="text-muted">{t(startName(service.start))}</span>}
        </Card>
      ))}
      <ApplyDialog changes={changes} describe={describe} onClose={() => setChanges(null)} onDone={refresh} />
    </div>
  );
}
