import { useCallback, useEffect, useState } from "react";
import { ApplyDialog, startName, useDescribe } from "../components/changes";
import { Alert, Badge, Card, cn, Loading } from "../components/ui";
import { api, type Change, type Service } from "../lib/api";
import { useStore, useT } from "../lib/store";

const control = "field";

export default function Services() {
  const t = useT();
  const server = useStore((s) => s.server);
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [services, setServices] = useState<Service[]>();
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<"changeable" | "third" | "orphan" | "all">("changeable");
  const [changes, setChanges] = useState<Change[] | null>(null);
  const describe = useDescribe([], services ?? [], []);

  const refresh = useCallback(() => { api.listServices().then(setServices).catch(fail); }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  if (!services) return <Loading label={t("loading")} />;

  const needle = search.trim().toLowerCase();
  const shown = services.filter((s) => (filter === "all" || (filter === "changeable" ? s.changeable : filter === "third" ? s.thirdParty : s.missing))
    && (!needle || `${s.display} ${s.name} ${s.description}`.toLowerCase().includes(needle)));

  return (
    <div className="flex flex-col gap-3">
      {server && <Alert tone="warn">{t("server.careful")}</Alert>}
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
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-semibold">{service.display}</span>
              <Badge tone={service.running ? "good" : "neutral"}>{t(service.running ? "svc.running" : "svc.stopped")}</Badge>
              {service.protected && <Badge tone="info">{t("startup.protected")}</Badge>}
              {service.missing && <Badge tone="warn">{t("startup.missing")}</Badge>}
            </div>
            <div className="text-muted">
              {service.name} · {service.thirdParty ? t("svc.third") : "Windows"}
            </div>
            {service.rule && <div className="mt-1 rounded-lg bg-surface-2 px-3 py-2">{service.rule.info[language]} {t("svc.suggested")}: {t(service.rule.suggested === "manual" ? "svc.manual" : "svc.disabled")}. {service.rule.effect[language]}</div>}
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
          ) : <Badge tone="neutral">{t(startName(service.start))}</Badge>}
        </Card>
      ))}
      <ApplyDialog changes={changes} describe={describe} onClose={() => setChanges(null)} onDone={refresh} />
    </div>
  );
}
