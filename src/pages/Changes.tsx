import { ArrowRight, Camera, Cog, GitCompare, Power, ShieldCheck, ThumbsUp, type LucideIcon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Alert, Badge, Button, Card, Dialog, Empty, Loading, Section } from "../components/ui";
import { api, type Changes as Report, type Difference } from "../lib/api";
import { useStore, useT, type Page } from "../lib/store";

const kinds: [Difference["kind"], LucideIcon, Page][] = [
  ["startup", Power, "startup"],
  ["service", Cog, "services"],
  ["setting", ShieldCheck, "privacy"],
];

export default function Changes() {
  const t = useT();
  const { go, fail, settings } = useStore();
  const language = settings.language;
  const [report, setReport] = useState<Report>();
  const [busy, setBusy] = useState(true);
  const [confirming, setConfirming] = useState(false);

  const load = useCallback(() => {
    setBusy(true);
    return api.changes().then(setReport).catch(fail).finally(() => setBusy(false));
  }, [fail]);
  useEffect(() => { load(); }, [load]);

  const save = () => {
    setConfirming(false);
    setBusy(true);
    api.saveReference().then(load).catch((error) => { setBusy(false); fail(error); });
  };

  if (busy) return <Loading label={t("changes.reading")} />;
  const differences = report?.differences ?? [];
  const taken = report?.taken ?? null;

  return (
    <div className="flex flex-col gap-4">
      <Card className="flex flex-wrap items-center gap-3">
        <p className="min-w-60 flex-1">
          {taken === null ? t("changes.none") : t("changes.since", { date: new Date(taken * 1000).toLocaleString(language) })}
        </p>
        {taken !== null && <Button onClick={load}><GitCompare size={15} />{t("changes.again")}</Button>}
        <Button variant={taken === null ? "primary" : "outline"} onClick={() => (differences.length ? setConfirming(true) : save())}>
          <Camera size={15} />{t("changes.save")}
        </Button>
      </Card>

      {taken !== null && !differences.length && <Card><Empty icon={ThumbsUp}>{t("changes.same")}</Empty></Card>}

      {kinds.map(([kind, icon, page]) => {
        const rows = differences.filter((d) => d.kind === kind);
        return rows.length ? (
          <Section key={kind} icon={icon} title={t(`changes.${kind}`)}
            action={<Button variant="link" onClick={() => go(page)}>{t("an.review")}<ArrowRight size={14} /></Button>}>
            <ul>
              {rows.map((d, index) => (
                <li key={index} className="flex flex-wrap items-center gap-3 border-t border-border py-2.5 first:border-t-0">
                  <span className="min-w-60 flex-1 break-words font-semibold">{d.name[language]}</span>
                  {!d.before && <Badge tone="warn">{t("changes.added")}</Badge>}
                  {!d.after && <Badge tone="neutral">{t("changes.removed")}</Badge>}
                  <span className="flex items-center gap-2 text-muted">
                    {d.before?.[language]}
                    {d.before && d.after && <ArrowRight size={14} aria-label={t("changes.now")} />}
                    <span className="font-semibold text-fg">{d.after?.[language]}</span>
                  </span>
                </li>
              ))}
            </ul>
          </Section>
        ) : null;
      })}

      {differences.length > 0 && <Alert>{t("changes.hint")}</Alert>}

      <Dialog open={confirming} title={t("changes.replace")} onClose={() => setConfirming(false)}>
        <p>{t("changes.replaceInfo", { n: differences.length })}</p>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setConfirming(false)}>{t("clean.cancel")}</Button>
          <Button variant="primary" onClick={save}>{t("changes.save")}</Button>
        </div>
      </Dialog>
    </div>
  );
}
