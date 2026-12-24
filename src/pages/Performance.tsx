import { Cpu, Gauge, HardDrive, MemoryStick, Network, Plug } from "lucide-react";
import { useState } from "react";
import { Chart, series } from "../components/chart";
import { Card, Loading, Section } from "../components/ui";
import { api, type Connection, type Performance as Reading } from "../lib/api";
import { number, size } from "../lib/format";
import { useStore, useT } from "../lib/store";
import { usePoll } from "../lib/usePoll";

const LIMIT = 100;
const push = (values: number[] = [], value: number) => [...values.slice(-59), value];

function Facts({ items }: { items: [string, string][] }) {
  return (
    <dl className="grid grid-cols-2 gap-2 md:grid-cols-4">
      {items.map(([name, value]) => (
        <div key={name} className="rounded-xl bg-surface-2 px-3 py-2"><dt className="text-xs text-muted">{name}</dt><dd className="font-semibold tabular-nums">{value}</dd></div>
      ))}
    </dl>
  );
}

export default function Performance() {
  const t = useT();
  const locale = useStore((s) => s.settings.language);
  const [reading, setReading] = useState<Reading>();
  const [history, setHistory] = useState<Record<string, number[]>>({});
  const [connections, setConnections] = useState<Connection[]>([]);
  const [filter, setFilter] = useState("");

  usePoll(api.performance, (next) => {
    setReading(next);
    setHistory((old) => {
      const updated: Record<string, number[]> = {
        cpu: push(old.cpu, next.cpu.total),
        memory: push(old.memory, (100 * next.memory.used) / next.memory.total),
      };
      for (const gpu of next.gpus) if (gpu.usage !== null) updated[`gpu ${gpu.name}`] = push(old[`gpu ${gpu.name}`], gpu.usage);
      for (const disk of next.disks) updated[`disk ${disk.name}`] = push(old[`disk ${disk.name}`], disk.active);
      return updated;
    });
  });
  usePoll(api.connections, setConnections);

  if (!reading) return <Loading label={t("loading")} />;

  const bytes = (value: number | null) => (value === null ? t("home.unavailable") : size(value, locale));
  const rate = (value: number) => `${size(value, locale)}/s`;
  const ghz = (hertz: number | null) => (hertz === null ? t("home.unavailable") : `${Math.round(hertz / 1e6)} MHz`);
  const { cpu, memory, gpus, disks, network } = reading;

  const needle = filter.trim().toLowerCase();
  const matching = connections.filter((c) =>
    !needle || `${c.name} ${c.pid} ${c.protocol} ${c.local} ${c.remote ?? ""} ${c.state}`.toLowerCase().includes(needle));

  return (
    <div className="flex flex-col gap-3">
      <Chart icon={Cpu} color={series[0]} title={t("home.cpu")} detail={`${t("perf.total")} ${number(cpu.total, locale)} %`} values={history.cpu ?? []} />
      <Card className="flex flex-col gap-3">
        <Facts items={[
          [t("perf.total"), `${number(cpu.total, locale)} %`],
          [t("perf.clock"), cpu.mhz === null ? t("home.unavailable") : `${number(cpu.mhz / 1000, locale, 2)} GHz`],
        ]} />
        <div>
          <div className="mb-1 text-muted">{t("perf.cores")}</div>
          <div className="flex h-16 items-end gap-1">
            {cpu.perCore.map((use, index) => (
              <div key={index} className="relative h-full flex-1 overflow-hidden rounded-md bg-muted/15" title={`${index}: ${Math.round(use)} %`}>
                <div className="absolute bottom-0 w-full rounded-md" style={{ height: `${use}%`, background: series[0] }} />
              </div>
            ))}
          </div>
        </div>
        <p className="text-muted">{t("perf.cpuTemperature")}</p>
      </Card>

      <Chart icon={MemoryStick} color={series[6]} title={t("home.memory")} detail={`${bytes(memory.used)} / ${bytes(memory.total)}`} values={history.memory ?? []} />
      <Card>
        <Facts items={[
          [t("perf.used"), bytes(memory.used)],
          [t("perf.available"), bytes(memory.available)],
          [t("perf.committed"), `${bytes(memory.committed)} / ${bytes(memory.commitLimit)}`],
          [t("perf.cached"), bytes(memory.cached)],
          [t("home.swap"), `${bytes(memory.swapUsed)} / ${bytes(memory.swapTotal)}`],
        ]} />
      </Card>

      {gpus.map((gpu) => (
        <div key={gpu.name} className="flex flex-col gap-2">
          <Chart icon={Gauge} color={series[2]} title={gpu.name} detail={gpu.usage === null ? t("home.unavailable") : `${Math.round(gpu.usage)} %`}
            values={history[`gpu ${gpu.name}`] ?? []} />
          <Card>
            <Facts items={[
              [t("perf.gpuMemory"), `${bytes(gpu.dedicatedUsed)} / ${bytes(gpu.dedicatedTotal)}`],
              [t("perf.gpuShared"), `${bytes(gpu.sharedUsed)} / ${bytes(gpu.sharedTotal)}`],
              [t("perf.temperature"), gpu.temperature === null ? t("home.unavailable") : `${Math.round(gpu.temperature)} °C`],
              [t("perf.gpuClock"), ghz(gpu.clock)],
              [t("perf.memoryClock"), ghz(gpu.memoryClock)],
            ]} />
          </Card>
        </div>
      ))}

      <h2 className="mt-2 text-base font-semibold">{t("perf.disks")}</h2>
      {disks.map((disk) => (
        <div key={disk.name} className="flex flex-col gap-2">
          <Chart icon={HardDrive} color={series[1]} title={t("perf.disk", { name: disk.name })} detail={`${t("perf.active")} ${Math.round(disk.active)} %`}
            values={history[`disk ${disk.name}`] ?? []} />
          <Card>
            <Facts items={[
              [t("perf.read"), rate(disk.read)],
              [t("perf.write"), rate(disk.write)],
              [t("perf.active"), `${number(disk.active, locale)} %`],
              [t("perf.latency"), `${number(disk.latencyMs, locale)} ms`],
            ]} />
          </Card>
        </div>
      ))}

      <Section icon={Network} title={t("perf.adapters")}>
        {network.map((adapter) => (
          <div key={adapter.name} className="flex justify-between border-t border-border py-1">
            <span>{adapter.name}</span>
            <span className="tabular-nums">↓ {rate(adapter.download)} · ↑ {rate(adapter.upload)}</span>
          </div>
        ))}
      </Section>

      <Card className="flex flex-col gap-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="flex items-center gap-2 text-base font-semibold"><Plug size={18} className="text-accent" />{t("perf.connections", { n: matching.length })}</h2>
          <input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder={t("perf.search")} aria-label={t("perf.search")}
            className="field w-64" />
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead className="text-left text-muted">
              <tr><th>{t("perf.process")}</th><th>{t("perf.local")}</th><th>{t("perf.remote")}</th><th>{t("perf.state")}</th></tr>
            </thead>
            <tbody>
              {matching.slice(0, LIMIT).map((c, index) => (
                <tr key={`${c.protocol} ${c.local} ${c.remote} ${index}`} className="border-t border-border">
                  <td className="py-1">{c.name} <span className="text-muted">({c.pid})</span></td>
                  <td>{c.protocol} {c.local}</td><td>{c.remote ?? "—"}</td><td>{c.state}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {matching.length > LIMIT && <p className="text-muted">{t("perf.shown", { n: LIMIT })}</p>}
      </Card>
    </div>
  );
}
