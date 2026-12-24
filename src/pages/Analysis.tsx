import { AppWindow, ArrowRight, Gauge, HardDrive, HeartPulse, ScanSearch, ShieldCheck, ThumbsUp, TriangleAlert, Sparkles, X, type LucideIcon } from "lucide-react";
import { Alert, Badge, Button, Card, Empty, Meter, Section, Stat, type Tone } from "../components/ui";
import { advise, areas, levels, type Area, type Importance } from "../lib/analysis";
import { checkNames, useAnalysis } from "../lib/analysisStore";
import { useStore, useT } from "../lib/store";

const areaIcons: Record<Area, LucideIcon> = { health: HeartPulse, space: HardDrive, performance: Gauge, apps: AppWindow, privacy: ShieldCheck };
const tones: Record<Importance, Tone> = { important: "bad", recommended: "warn", optional: "info" };
const icons: Record<Importance, LucideIcon> = { important: TriangleAlert, recommended: ThumbsUp, optional: Sparkles };

export default function Analysis() {
  const t = useT();
  const { go, settings } = useStore();
  const { running, done, readings, failed, finished, run, cancel } = useAnalysis();
  const language = settings.language;
  const advice = readings ? advise(readings, language) : [];
  const clear = areas.filter((area) => !advice.some((a) => a.area === area));

  return (
    <div className="flex flex-col gap-4">
      <Card className="flex flex-wrap items-center gap-3">
        <p className="min-w-60 flex-1">{t("an.intro")}</p>
        {running
          ? <Button onClick={cancel}><X size={15} />{t("clean.cancel")}</Button>
          : <Button variant="primary" onClick={run}><ScanSearch size={15} />{t(finished ? "an.again" : "an.start")}</Button>}
        {running && (
          <div className="w-full" aria-live="polite">
            <div className="mb-1 text-xs text-muted">{t(`an.check.${running}`)} ({done + 1}/{checkNames.length})</div>
            <Meter value={(100 * done) / checkNames.length} label={t("an.start")} />
          </div>
        )}
      </Card>

      {finished && (
        <>
          <div className="grid gap-3 sm:grid-cols-3">
            {levels.map((level) => (
              <Stat key={level} icon={icons[level]} tone={tones[level]} label={t(`an.level.${level}`)} value={advice.filter((a) => a.level === level).length} />
            ))}
          </div>
          <p className="text-muted">{t("an.done", { time: new Date(finished).toLocaleTimeString(language) })}</p>
          {failed.length > 0 && <Alert tone="warn">{t("an.failed", { names: failed.map((c) => t(`an.check.${c}`)).join(", ") })}</Alert>}
          {!advice.length && <Card><Empty icon={ThumbsUp}>{t("an.nothing")}</Empty></Card>}

          {areas.filter((area) => !clear.includes(area)).map((area) => (
            <Section key={area} icon={areaIcons[area]} title={t(`an.area.${area}`)}>
              <ul>
                {advice.filter((a) => a.area === area).map((a) => (
                  <li key={a.id} className="flex flex-wrap items-center gap-3 border-t border-border py-3 first:border-t-0">
                    <div className="min-w-60 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-semibold">{t(a.title, a.values)}</span>
                        <Badge tone={tones[a.level]}>{t(`an.level.${a.level}`)}</Badge>
                      </div>
                      <p className="break-words text-muted">{t(a.reason, a.values)}</p>
                    </div>
                    <Button onClick={() => go(a.page, a.tab)}>{t("an.review")}<ArrowRight size={14} /></Button>
                  </li>
                ))}
              </ul>
            </Section>
          ))}
          {advice.length > 0 && clear.length > 0 && <Alert tone="good">{t("an.clear", { names: clear.map((a) => t(`an.area.${a}`)).join(", ") })}</Alert>}
        </>
      )}
    </div>
  );
}
