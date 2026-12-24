import { LayoutGrid, Rocket, SquareArrowOutUpRight } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Alert, Button, Loading, Section, Switch } from "../components/ui";
import { api, type LauncherConfig } from "../lib/api";
import { useStore, useT } from "../lib/store";

const control = "field";

export default function LauncherSettings() {
  const t = useT();
  const fail = useStore((s) => s.fail);
  const [view, setView] = useState<{ config: LauncherConfig; startWithWindows: boolean; failed: string[] }>();
  const [hotkey, setHotkey] = useState("");

  const refresh = useCallback(() => {
    api.launcherConfig().then((v) => { setView(v); setHotkey(v.config.hotkey); }).catch(fail);
  }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  if (!view) return <Loading label={t("loading")} />;
  const { config } = view;
  const save = (change: Partial<LauncherConfig>) => api.saveLauncher({ ...config, ...change }).then(refresh).catch(fail);
  const number = (key: "columns" | "rows" | "iconSize", min: number, max: number, step = 1) => (
    <label className="flex items-center justify-between gap-3 border-t border-border py-2">
      <span>{t(`launch.${key}`)}: {config[key]}</span>
      <input type="range" min={min} max={max} step={step} value={config[key]} onChange={(e) => save({ [key]: Number(e.target.value) })} />
    </label>
  );
  const toggle = (label: string, info: string, checked: boolean, onChange: (value: boolean) => void) => (
    <div className="flex items-center gap-3 border-t border-border py-2">
      <div className="min-w-0 flex-1"><div className="font-semibold">{label}</div><div className="text-muted">{info}</div></div>
      <Switch label={label} checked={checked} onChange={onChange} />
    </div>
  );

  return (
    <div className="flex flex-col gap-3">
      <Alert>{t("launch.intro")}</Alert>
      <Section icon={Rocket} title={t("launch.activation")}>
        {toggle(t("launch.enable"), t("launch.enableInfo"), config.enabled, (enabled) => save({ enabled }))}
        {toggle(t("launch.startup"), t("launch.startupInfo"), view.startWithWindows, (on) => api.setStartWithWindows(on).then(refresh).catch(fail))}
        <div className="flex flex-wrap items-center gap-2 border-t border-border py-2">
          <span className="flex-1">{t("launch.hotkey")}</span>
          <input value={hotkey} onChange={(e) => setHotkey(e.target.value)} aria-label={t("launch.hotkey")} className={control} />
          <Button disabled={hotkey === config.hotkey} onClick={() => save({ hotkey })}>{t("keys.save")}</Button>
        </div>
        {view.failed.includes(config.hotkey) && <Alert tone="warn">{t("keys.taken", { keys: config.hotkey })}</Alert>}
        <Button variant="primary" className="mt-2" onClick={() => api.openLauncher().catch(fail)}><SquareArrowOutUpRight size={15} />{t("launch.open")}</Button>
      </Section>
      <Section icon={LayoutGrid} title={t("launch.look")}>
        {number("columns", 3, 12)}
        {number("rows", 2, 10)}
        {number("iconSize", 32, 128, 8)}
        {toggle(t("launch.labels"), "", config.labels, (labels) => save({ labels }))}
        <label className="flex items-center justify-between gap-3 border-t border-border py-2">
          <span>{t("launch.background")}</span>
          <select value={config.background} className={control} onChange={(e) => save({ background: e.target.value as LauncherConfig["background"] })}>
            {(["dark", "light", "blue", "green", "purple"] as const).map((id) => <option key={id} value={id}>{t(`launch.bg.${id}`)}</option>)}
          </select>
        </label>
        <div aria-hidden className="mt-3 grid justify-center gap-2 rounded-xl bg-surface-2 p-4" style={{ gridTemplateColumns: `repeat(${config.columns}, 1.25rem)` }}>
          {Array.from({ length: config.columns * config.rows }, (_, i) => <span key={i} className="size-5 rounded-md bg-accent/40" />)}
        </div>
      </Section>
    </div>
  );
}
