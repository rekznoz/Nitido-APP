import { useEffect, useState } from "react";
import { Chart } from "../components/chart";
import { Button, Card } from "../components/ui";
import { api, type Metrics, type SystemInfo } from "../lib/api";
import { number, size } from "../lib/format";
import { useStore, useT } from "../lib/store";
import { usePoll } from "../lib/usePoll";

interface Sample { cpu: number; memory: number }

export default function Dashboard() {
  const t = useT();
  const { go, fail, settings } = useStore();
  const [info, setInfo] = useState<SystemInfo>();
  const [metrics, setMetrics] = useState<Metrics>();
  const [samples, setSamples] = useState<Sample[]>([]);
  const locale = settings.language;

  useEffect(() => { api.systemInfo().then(setInfo).catch(fail); }, [fail]);

  usePoll(api.metrics, (next) => {
    setMetrics(next);
    setSamples((old) => [...old.slice(-59), { cpu: next.cpu, memory: (100 * next.memoryUsed) / next.memoryTotal }]);
  });

  if (!info || !metrics) return <p className="text-muted">{t("loading")}</p>;

  const up = metrics.uptime;
  return (
    <div className="flex flex-col gap-3">
      <p className="text-muted">
        {info.host} · {info.windows} {info.edition} (build {info.build}) ·{" "}
        {t("home.uptime", { d: Math.floor(up / 86400), h: Math.floor(up / 3600) % 24, m: Math.floor(up / 60) % 60 })}
      </p>
      {info.rebootPending && <Card className="border-amber-500/60">{t("home.reboot")}</Card>}
      {info.build < 22000 && <Card className="border-amber-500/60">{t("home.win10")}</Card>}

      <div className="grid gap-3 lg:grid-cols-2">
        <Chart title={t("home.cpu")} detail={`${Math.round(metrics.cpu)} %`} values={samples.map((s) => s.cpu)} />
        <Chart title={t("home.memory")} values={samples.map((s) => s.memory)}
          detail={`${size(metrics.memoryUsed, locale)} / ${size(metrics.memoryTotal, locale)}`} />
      </div>

      <Card className="grid gap-x-6 gap-y-2 md:grid-cols-2">
        <div><h2 className="font-semibold">{t("home.cpu")}</h2>{info.cpu}<div className="text-muted">{t("home.cores", { n: info.cores })}</div></div>
        <div><h2 className="font-semibold">{t("home.gpu")}</h2>{info.gpus.length ? info.gpus.map((g) => <div key={g}>{g}</div>) : t("home.unavailable")}</div>
        <div><h2 className="font-semibold">{t("home.network")}</h2>↓ {size(metrics.download, locale)}/s · ↑ {size(metrics.upload, locale)}/s</div>
        <div><h2 className="font-semibold">{t("home.swap")}</h2>{size(metrics.swapUsed, locale)} / {size(metrics.swapTotal, locale)}</div>
        {metrics.battery !== null && <div><h2 className="font-semibold">{t("home.battery")}</h2>{metrics.battery} %</div>}
      </Card>

      <Card className="flex flex-col gap-3">
        <h2 className="font-semibold">{t("home.storage")}</h2>
        {metrics.disks.map((disk) => (
          <div key={disk.mount}>
            <div className="mb-1 flex justify-between"><span>{disk.mount}</span>
              <span className="text-muted">{t("home.free", { free: size(disk.free, locale), total: size(disk.total, locale) })}</span></div>
            <div role="progressbar" aria-label={disk.mount} aria-valuemin={0} aria-valuemax={100}
              aria-valuenow={Math.round((100 * (disk.total - disk.free)) / disk.total)}
              className="h-2 overflow-hidden rounded-full bg-border">
              <div className="h-full bg-accent" style={{ width: `${(100 * (disk.total - disk.free)) / disk.total}%` }} />
            </div>
          </div>
        ))}
      </Card>

      <div><Button variant="primary" onClick={() => go("cleanup")}>{t("home.scan")}</Button></div>

      <Card>
        <h2 className="mb-2 font-semibold">{t("home.processes")}</h2>
        <table className="w-full">
          <tbody>
            {metrics.processes.map((p) => (
              <tr key={p.pid} className="border-t border-border">
                <td className="py-1">{p.name} <span className="text-muted">({p.pid})</span></td>
                <td className="text-right tabular-nums">{number(p.cpu, locale)} %</td>
                <td className="w-28 text-right tabular-nums">{size(p.memory, locale)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Card>
    </div>
  );
}
