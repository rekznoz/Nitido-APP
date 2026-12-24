import { BatteryMedium, CircuitBoard, HardDrive, History, Network as NetworkIcon, OctagonAlert, Wrench } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Bars, Ring } from "../components/chart";
import { Alert, Badge, Button, Card, Dialog, Loading, Section, Tabs } from "../components/ui";
import { DiskCard } from "../components/disks";
import { api, type DiskHealth, type Driver, type MaintenanceStatus, type Network, type Recurring, type Repair, type UpdateResult } from "../lib/api";
import { useStore, useT } from "../lib/store";

const tabs = ["repair", "disks", "errors", "update", "drivers", "network"] as const;
const tabIcons = { repair: Wrench, disks: HardDrive, errors: OctagonAlert, update: History, drivers: CircuitBoard, network: NetworkIcon };

/** Loads when first shown; `undefined` while loading. */
function useLoad<T>(load: () => Promise<T>) {
  const fail = useStore((s) => s.fail);
  const [value, setValue] = useState<T>();
  useEffect(() => { load().then(setValue).catch(fail); }, [load, fail]);
  return value;
}

function Action({ title, info, children }: { title: string; info: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-3 border-t border-border py-2 first:border-t-0">
      <div className="min-w-0 flex-1">
        <div className="font-semibold">{title}</div>
        <div className="text-muted">{info}</div>
      </div>
      {children}
    </div>
  );
}

type Start = (repair: Repair) => void;

function Repairs({ start, busy }: { start: Start; busy: boolean }) {
  const t = useT();
  const server = useStore((s) => s.server);
  const fail = useStore((s) => s.fail);
  return (
    <>
      <Card>
        <p className="mb-1 text-muted">{t("maint.consoleNote")}</p>
        {(["sfcVerify", "sfcScan", "dismScan", "dismRestore"] as const).map((id) => (
          <Action key={id} title={t(`maint.${id}`)} info={t(`maint.${id}Info`)}>
            <Button disabled={busy} onClick={() => start(id)}>{t("maint.run")}</Button>
          </Action>
        ))}
      </Card>
      <Card>
        {server ? <p className="py-2 text-muted">{t("server.noRestore")}</p> : (
        <Action title={t("maint.restorePoint")} info={t("maint.restorePointInfo")}>
          <Button disabled={busy} onClick={() => start("restorePoint")}>{t("maint.create")}</Button>
        </Action>
        )}
        {(server ? (["troubleshoot"] as const) : (["restore", "protection", "troubleshoot"] as const)).map((id) => (
          <Action key={id} title={t(`maint.${id}`)} info={t(`maint.${id}Info`)}>
            <Button onClick={() => api.openWindowsTool(id).catch(fail)}>{t("maint.open")}</Button>
          </Action>
        ))}
      </Card>
    </>
  );
}

function Disks({ status, start, busy }: { status: MaintenanceStatus; start: Start; busy: boolean }) {
  const t = useT();
  const disks = useLoad<DiskHealth[]>(api.diskHealth);
  return (
    <>
      <p className="text-muted">{t("smart.note")}</p>
      {!disks ? <Loading label={t("loading")} /> : (
        <div className="grid items-start gap-3 lg:grid-cols-2">
          {disks.map((disk, index) => <DiskCard key={index} disk={disk} />)}
        </div>
      )}
      <Card>
        {status.volumes.map((volume) => (
          <Action key={volume.drive} title={`${volume.drive} ${volume.file_system}`} info={t("maint.volumeInfo")}>
            <Button disabled={busy || volume.file_system !== "NTFS"} onClick={() => start({ checkDisk: { drive: volume.drive } })}>{t("maint.check")}</Button>
            <Button disabled={busy} onClick={() => start({ optimize: { drive: volume.drive } })}>{t("maint.optimize")}</Button>
          </Action>
        ))}
      </Card>
    </>
  );
}

function Errors() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const errors = useLoad<Recurring[]>(api.recurringErrors);
  if (!errors) return <Loading label={t("loading")} />;
  return (
    <>
    {errors.length > 0 && (
      <Section icon={OctagonAlert} tone="warn" title={t("maint.frequent")}>
        <Bars color="var(--warn)" format={(n) => t("maint.times", { n })}
          items={[...errors].sort((a, b) => b.count - a.count).slice(0, 6).map((e) => ({ name: `${e.provider} · ${e.event}`, value: e.count }))} />
      </Section>
    )}
    <Card>
      <p className="text-muted">{t("maint.errorsNote")}</p>
      {errors.length === 0 && <p>{t("maint.noErrors")}</p>}
      {errors.map((e) => (
        <div key={`${e.log}${e.provider}${e.event}`} className="border-t border-border py-2">
          <div className="font-semibold">{e.provider} · {e.event}{e.critical && <Badge tone="bad">{t("maint.critical")}</Badge>}</div>
          <div className="text-muted">{e.log} · {t("maint.times", { n: e.count })} · {new Date(e.last).toLocaleString(language)}</div>
          {e.message && <div className="line-clamp-3 break-words" title={e.message}>{e.message}</div>}
        </div>
      ))}
    </Card>
    </>
  );
}

function Updates() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const updates = useLoad<UpdateResult[]>(api.updateHistory);
  return (
    <Card>
      <Action title="Windows Update" info={t("maint.updateNote")}>
        <Button onClick={() => api.openWindowsTool("update").catch(fail)}>{t("maint.open")}</Button>
      </Action>
      {!updates ? <Loading label={t("loading")} /> : (
        <>
          <div className="my-3 flex flex-wrap items-center gap-4">
            <Ring size={96} color="var(--good)" value={(100 * updates.filter((u) => u.ok).length) / Math.max(1, updates.length)} label={t("maint.installed")} />
            <p>{t("maint.updateCount", { n: updates.length, failed: updates.filter((u) => !u.ok).length })}</p>
          </div>
          {[...updates].sort((a, b) => Number(a.ok) - Number(b.ok)).map((u, index) => (
            <div key={index} className="border-t border-border py-1.5">
              <div className="flex flex-wrap items-center gap-2"><Badge tone={u.ok ? "good" : "bad"}>{t(u.ok ? "maint.installed" : "maint.failed")}</Badge><span>{u.message}</span></div>
              <div className="text-muted">{new Date(u.time).toLocaleString(language)}</div>
            </div>
          ))}
        </>
      )}
    </Card>
  );
}

function Drivers() {
  const t = useT();
  const drivers = useLoad<Driver[]>(api.listDrivers);
  const [search, setSearch] = useState("");
  if (!drivers) return <Loading label={t("loading")} />;
  const needle = search.trim().toLowerCase();
  const shown = drivers.filter((d) => !needle || `${d.device} ${d.vendor}`.toLowerCase().includes(needle));
  return (
    <Card>
      <p className="text-muted">{t("maint.driversNote")}</p>
      <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("maint.searchDriver")} aria-label={t("maint.searchDriver")}
        className="field my-2 w-full" />
      {shown.map((d, index) => (
        <div key={index} className="border-t border-border py-1.5">
          <div className="break-all font-semibold">{d.device}</div>
          <div className="text-muted">{[d.vendor, d.version, d.date].filter(Boolean).join(" · ")}</div>
          <div className="flex flex-wrap gap-1">
            {d.problem !== 0 && <Badge tone="bad">{t("maint.problem", { n: d.problem })}</Badge>}
            {!d.signed && <Badge tone="warn">{t("maint.unsigned")}</Badge>}
          </div>
        </div>
      ))}
    </Card>
  );
}

function Net() {
  const t = useT();
  const fail = useStore((s) => s.fail);
  const [result, setResult] = useState<Network>();
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const yes = (value: boolean) => <Badge tone={value ? "good" : "bad"}>{t(value ? "maint.ok" : "maint.noAnswer")}</Badge>;
  return (
    <Card>
      <Action title={t("maint.diagnose")} info={t("maint.diagnoseInfo")}>
        <Button variant="primary" disabled={busy} onClick={() => {
          setBusy(true);
          api.networkDiagnosis().then(setResult).catch(fail).finally(() => setBusy(false));
        }}>{t(busy ? "loading" : "maint.run")}</Button>
      </Action>
      <Action title={t("maint.flush")} info={t("maint.flushInfo")}>
        <Button onClick={() => api.flushDns().then(() => setMessage(t("maint.flushed"))).catch(fail)}>{t("maint.run")}</Button>
      </Action>
      {message && <p role="status">{message}</p>}
      {result && (
        <div className="border-t border-border pt-2">
          {result.adapters.length === 0 && <p className="text-amber-500">{t("maint.noAdapter")}</p>}
          {result.adapters.map((a) => (
            <div key={a.name} className="mb-2">
              <div className="font-semibold">{a.name}</div>
              <div className="break-all text-muted">IP {a.addresses} · DNS {a.dns || "—"}</div>
              {a.gateway && <div>{t("maint.gateway")} {a.gateway}: {a.gateway_ms === null ? <span className="text-amber-500">{t("maint.noPing")}</span> : `${a.gateway_ms} ms`}</div>}
            </div>
          ))}
          <div>{t("maint.names")}: {yes(result.resolves)}</div>
          <div>{t("maint.internet")}: {yes(result.connects)}</div>
        </div>
      )}
    </Card>
  );
}

export default function Maintenance() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [status, setStatus] = useState<MaintenanceStatus>();
  const [tab, setTab] = useState<(typeof tabs)[number]>(
    () => tabs.find((id) => id === useStore.getState().tab) ?? "repair");
  const [asking, setAsking] = useState<Repair | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [battery, setBattery] = useState("");

  const refresh = useCallback(() => { api.maintenanceStatus().then(setStatus).catch(fail); }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  if (!status) return <p className="text-muted">{t("loading")}</p>;

  const name = (repair: Repair) => typeof repair === "string" ? t(`maint.${repair}`)
    : "checkDisk" in repair ? `${t("maint.check")} ${repair.checkDisk.drive}` : `${t("maint.optimize")} ${repair.optimize.drive}`;

  async function run(repair: Repair) {
    setAsking(null);
    setBusy(true);
    setMessage(t("maint.running"));
    try {
      const code = await api.runRepair(repair);
      setMessage(t(code === 0 ? "maint.finished" : code === 3010 ? "maint.finishedRestart" : "maint.finishedCode", { code }));
    } catch (error) {
      setMessage("");
      if (String(error) !== "cancelled") fail(error);
    }
    setBusy(false);
    refresh();
  }

  async function readBattery() {
    try {
      const b = await api.batteryHealth();
      setBattery(t("maint.batteryResult", { wear: Math.max(0, 100 - (b.full / b.design) * 100).toFixed(1), full: b.full.toLocaleString(language), design: b.design.toLocaleString(language), cycles: b.cycles ?? "—" }));
    } catch (error) {
      fail(error);
    }
  }

  return (
    <div className="flex flex-col gap-3">
      {status.pendingReboot.length > 0 && <Alert tone="warn">{t("maint.pending")}: {status.pendingReboot.map((r) => t(`maint.reason.${r}`)).join(", ")}.</Alert>}
      {status.hasBattery && (
        <Card>
          <BatteryMedium size={18} className="text-accent" />
          <Action title={t("maint.battery")} info={battery || t("maint.batteryInfo")}>
            <Button onClick={readBattery}>{t("maint.run")}</Button>
          </Action>
        </Card>
      )}
      <Tabs value={tab} onChange={setTab} options={tabs.map((id) => ({ id, label: t(`maint.tab.${id}`), icon: tabIcons[id] }))} />
      {message && <Alert>{message}</Alert>}
      {tab === "repair" && <Repairs start={setAsking} busy={busy} />}
      {tab === "disks" && <Disks status={status} start={setAsking} busy={busy} />}
      {tab === "errors" && <Errors />}
      {tab === "update" && <Updates />}
      {tab === "drivers" && <Drivers />}
      {tab === "network" && <Net />}

      <Dialog open={asking !== null} onClose={() => setAsking(null)} title={asking ? name(asking) : ""}>
        {asking && <p>{typeof asking === "string" ? t(`maint.${asking}Info`) : t("maint.volumeInfo")}</p>}
        <p className="text-muted">{t("maint.confirm")}</p>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setAsking(null)}>{t("clean.cancel")}</Button>
          <Button variant="primary" onClick={() => asking && run(asking)}>{t("maint.run")}</Button>
        </div>
      </Dialog>
    </div>
  );
}
