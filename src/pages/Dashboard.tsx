import { Clock, Cpu, MemoryStick, Monitor, Network, Power, ScanSearch, ShieldCheck, HardDrive, ListTree } from "lucide-react";
import { useEffect, useState } from "react";
import { Bars, Chart, Ring, series } from "../components/chart";
import { Alert, Button, Loading, Section, Stat } from "../components/ui";
import { useAnalysis } from "../lib/analysisStore";
import { api, type DiskHealth, type Metrics, type SystemInfo } from "../lib/api";
import { number, size } from "../lib/format";
import { useStore, useT } from "../lib/store";
import { usePoll } from "../lib/usePoll";

interface Sample { cpu: number; memory: number }

/** Green-to-red only says how full something is; the number is always beside it. */
const fill = (percent: number) => (percent >= 90 ? "var(--bad)" : percent >= 75 ? "var(--warn)" : "var(--accent)");

export default function Dashboard() {
  const t = useT();
  const { go, fail, settings } = useStore();
  const [info, setInfo] = useState<SystemInfo>();
  const [metrics, setMetrics] = useState<Metrics>();
  const [samples, setSamples] = useState<Sample[]>([]);
  const [startup, setStartup] = useState<{ on: number; total: number }>();
  const [failing, setFailing] = useState<DiskHealth[]>([]);
  const [privacy, setPrivacy] = useState<{ on: number; total: number }>();
  const locale = settings.language;

  useEffect(() => {
    api.systemInfo().then(setInfo).catch(fail);
    api.diskHealth().then((all) => setFailing(all.filter((d) => d.verdict === "risk"))).catch(fail);
    api.listStartup().then((all) => setStartup({ on: all.filter((e) => e.enabled).length, total: all.length })).catch(fail);
    api.listPrivacy().then((all) => {
      const mine = all.filter((p) => !p.category.startsWith("look-") && p.compatible && p.private !== null);
      setPrivacy({ on: mine.filter((p) => p.private).length, total: mine.length });
    }).catch(fail);
  }, [fail]);

  usePoll(api.metrics, (next) => {
    setMetrics(next);
    setSamples((old) => [...old.slice(-59), { cpu: next.cpu, memory: (100 * next.memoryUsed) / next.memoryTotal }]);
  });

  if (!info || !metrics) return <Loading label={t("loading")} />;

  const up = metrics.uptime;
  const memory = (100 * metrics.memoryUsed) / metrics.memoryTotal;
  return (
    <div className="flex flex-col gap-5">
      {failing.map((disk) => (
        <Alert key={disk.name + disk.letters.join()} tone="bad">
          {t("smart.warning", { disk: [disk.letters.join(" "), disk.name].filter(Boolean).join(" · ") })}{" "}
          <Button variant="link" onClick={() => go("maintenance")}>{t("smart.see")}</Button>
        </Alert>
      ))}
      {info.rebootPending && <Alert tone="warn">{t("home.reboot")}</Alert>}
      {!info.server && info.build < 22000 && <Alert tone="warn">{t("home.win10")}</Alert>}
      {info.server && <Alert>{t("server.note")}</Alert>}

      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Stat icon={Power} tone="info" label={t("nav.startup")} value={startup?.on ?? "…"} hint={startup && t("home.startupHint", { total: startup.total })} onClick={() => go("startup")} />
        <Stat icon={ShieldCheck} tone="good" label={t("nav.privacy")} value={privacy ? `${privacy.on}/${privacy.total}` : "…"} hint={t("home.privacyHint")} onClick={() => go("privacy")} />
        <Stat icon={ScanSearch} label={t("nav.analysis")} value={t("home.analyze")} hint={t("home.analyzeHint")} onClick={() => { useAnalysis.getState().run(); go("analysis"); }} />
        <Stat icon={Clock} tone="neutral" label={t("home.on")} value={t("home.span", { d: Math.floor(up / 86400), h: Math.floor(up / 3600) % 24, m: Math.floor(up / 60) % 60 })} hint={info.host} />
      </div>

      <Section icon={HardDrive} title={t("home.usage")}>
        <div className="flex flex-wrap justify-around gap-5">
          <Ring value={metrics.cpu} label={t("home.cpu")} caption={t("home.cores", { n: info.cores })} color={fill(metrics.cpu)} />
          <Ring value={memory} label={t("home.memory")} caption={`${size(metrics.memoryUsed, locale)} / ${size(metrics.memoryTotal, locale)}`} color={fill(memory)} />
          {metrics.disks.map((disk) => {
            const used = (100 * (disk.total - disk.free)) / disk.total;
            return <Ring key={disk.mount} value={used} label={disk.mount} caption={t("home.free", { free: size(disk.free, locale), total: size(disk.total, locale) })} color={fill(used)} />;
          })}
          {metrics.battery !== null && <Ring value={metrics.battery} label={t("home.battery")} color="var(--good)" />}
        </div>
      </Section>

      <div className="grid gap-3 lg:grid-cols-2">
        <Chart icon={Cpu} color={series[0]} title={t("home.cpu")} detail={info.cpu} values={samples.map((s) => s.cpu)} />
        <Chart icon={MemoryStick} color={series[6]} title={t("home.memory")} values={samples.map((s) => s.memory)}
          detail={`${size(metrics.memoryUsed, locale)} / ${size(metrics.memoryTotal, locale)}`} />
      </div>

      <div className="grid gap-3 lg:grid-cols-2">
        <Section icon={Monitor} title={t("home.computer")}>
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2">
            <dt className="text-muted">{t("home.system")}</dt><dd>{info.windows} {info.edition} (build {info.build})</dd>
            <dt className="text-muted">{t("home.cpu")}</dt><dd>{info.cpu}</dd>
            <dt className="text-muted">{t("home.gpu")}</dt><dd>{info.gpus.length ? info.gpus.map((g) => <div key={g}>{g}</div>) : t("home.unavailable")}</dd>
            <dt className="text-muted">{t("home.swap")}</dt><dd>{size(metrics.swapUsed, locale)} / {size(metrics.swapTotal, locale)}</dd>
            <dt className="flex items-center gap-1 text-muted"><Network size={14} />{t("home.network")}</dt><dd className="tabular-nums">↓ {size(metrics.download, locale)}/s · ↑ {size(metrics.upload, locale)}/s</dd>
          </dl>
        </Section>
        <Section icon={ListTree} title={t("home.processes")} action={<Button variant="link" onClick={() => go("processes")}>{t("home.all")}</Button>}>
          <Bars format={(v) => `${number(v, locale)} %`} items={metrics.processes.map((p) => ({ name: `${p.name} (${p.pid}) · ${size(p.memory, locale)}`, value: p.cpu }))} />
        </Section>
      </div>
    </div>
  );
}
