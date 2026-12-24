import { ArrowRightLeft, Ban, Zap } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Alert, Button, Dialog, Loading, Section, Switch } from "../components/ui";
import { api, type KeyAction, type KeyboardConfig, type KeyboardView, type LauncherApp } from "../lib/api";
import { useStore, useT } from "../lib/store";

const control = "field";
const ACTIONS = ["volumeUp", "volumeDown", "mute", "playPause", "next", "previous", "stop", "launcher", "openApp"] as const;

export default function Keyboard() {
  const t = useT();
  const fail = useStore((s) => s.fail);
  const [view, setView] = useState<KeyboardView>();
  const [apps, setApps] = useState<LauncherApp[]>([]);
  const [keys, setKeys] = useState("");
  const [kind, setKind] = useState<(typeof ACTIONS)[number]>("playPause");
  const [app, setApp] = useState("");
  const [profile, setProfile] = useState("");
  const [excluded, setExcluded] = useState("");
  const [mapping, setMapping] = useState<[number, number][]>([]);
  const [from, setFrom] = useState(0x3a);
  const [to, setTo] = useState(0x1d);
  const [asking, setAsking] = useState<"apply" | "clear" | null>(null);
  const [message, setMessage] = useState("");

  const refresh = useCallback(() => {
    api.keyboardConfig().then((v) => { setView(v); setMapping(v.mapping ?? []); }).catch(fail);
  }, [fail]);
  useEffect(() => { refresh(); api.launcherApps().then(setApps).catch(fail); }, [refresh, fail]);

  if (!view) return <Loading label={t("loading")} />;
  const { config } = view;
  const active = config.profiles[config.active];
  const save = (change: Partial<KeyboardConfig>) => api.saveKeyboard({ ...config, ...change }).then(refresh).catch(fail);
  const setBindings = (bindings: typeof active.bindings) =>
    save({ profiles: config.profiles.map((p, i) => (i === config.active ? { ...p, bindings } : p)) });
  const actionName = (action: KeyAction) => typeof action === "string" ? t(`keys.${action}`)
    : `${t("keys.openApp")}: ${apps.find((a) => a.id === action.openApp)?.name ?? action.openApp}`;
  const keyName = (code: number) => view.keys.find((k) => k[1] === code)?.[0] ?? `0x${code.toString(16)}`;

  async function applyMap() {
    const next = asking === "clear" ? null : mapping;
    setAsking(null);
    try {
      await api.setKeymap(next);
      setMessage(t("keys.restart"));
      refresh();
    } catch (error) {
      if (String(error) !== "cancelled") fail(error);
    }
  }

  return (
    <div className="flex flex-col gap-3">
      <p className="text-muted">{t("keys.intro")}</p>
      {message && <Alert tone="good">{message}</Alert>}
      <Section icon={Zap} title={t("keys.shortcuts")}>
        <div className="flex items-center gap-3 py-1">
          <div className="min-w-0 flex-1"><div className="font-semibold">{t("keys.enable")}</div><div className="text-muted">{t("keys.enableInfo")}</div></div>
          <Switch label={t("keys.enable")} checked={config.enabled} onChange={(enabled) => save({ enabled })} />
        </div>
        <div className="flex flex-wrap items-center gap-2 border-t border-border py-2">
          <span>{t("keys.profile")}</span>
          <select value={config.active} className={control} aria-label={t("keys.profile")} onChange={(e) => save({ active: Number(e.target.value) })}>
            {config.profiles.map((p, i) => <option key={i} value={i}>{p.name}</option>)}
          </select>
          <input value={profile} maxLength={40} onChange={(e) => setProfile(e.target.value)} placeholder={t("keys.newProfile")} aria-label={t("keys.newProfile")} className={control} />
          <Button disabled={!profile.trim() || config.profiles.length >= 10}
            onClick={() => { save({ profiles: [...config.profiles, { name: profile.trim(), bindings: [] }], active: config.profiles.length }); setProfile(""); }}>{t("keys.add")}</Button>
          {config.profiles.length > 1 && (
            <Button variant="link" onClick={() => save({ profiles: config.profiles.filter((_, i) => i !== config.active), active: 0 })}>{t("keys.removeProfile")}</Button>
          )}
        </div>
        {active.bindings.map((binding, index) => (
          <div key={binding.keys} className="flex items-center gap-3 border-t border-border py-1.5">
            <kbd className="w-44 shrink-0 rounded-lg border border-border bg-surface-2 px-2 py-1 text-center font-mono text-xs">{binding.keys}</kbd>
            <span className="min-w-0 flex-1">{actionName(binding.action)}{view.failed.includes(binding.keys) && <span className="text-amber-500"> · {t("keys.taken", { keys: binding.keys })}</span>}</span>
            <Button variant="link" onClick={() => setBindings(active.bindings.filter((_, i) => i !== index))}>{t("keys.remove")}</Button>
          </div>
        ))}
        <div className="flex flex-wrap items-center gap-2 border-t border-border pt-2">
          <input value={keys} onChange={(e) => setKeys(e.target.value)} placeholder="Ctrl+Alt+P / F9" aria-label={t("keys.shortcut")} className={control} />
          <select value={kind} className={control} aria-label={t("keys.action")} onChange={(e) => setKind(e.target.value as typeof kind)}>
            {ACTIONS.map((id) => <option key={id} value={id}>{t(`keys.${id}`)}</option>)}
          </select>
          {kind === "openApp" && (
            <select value={app} className={control} aria-label={t("keys.openApp")} onChange={(e) => setApp(e.target.value)}>
              <option value="">…</option>
              {apps.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
            </select>
          )}
          <Button variant="primary" disabled={!keys.trim() || (kind === "openApp" && !app)}
            onClick={() => { setBindings([...active.bindings, { keys: keys.trim(), action: kind === "openApp" ? { openApp: app } : kind }]); setKeys(""); }}>{t("keys.add")}</Button>
        </div>
      </Section>
      <Section icon={Ban} tone="neutral" title={t("keys.excluded")} subtitle={t("keys.excludedInfo")}>
        <div className="flex flex-wrap gap-2">
          {config.excluded.map((name) => (
            <Button key={name} onClick={() => save({ excluded: config.excluded.filter((e) => e !== name) })}>{name} ×</Button>
          ))}
          <input value={excluded} onChange={(e) => setExcluded(e.target.value)} placeholder="juego.exe" aria-label={t("keys.excluded")} className={control} />
          <Button disabled={!excluded.trim()} onClick={() => { save({ excluded: [...config.excluded, excluded.trim().toLowerCase()] }); setExcluded(""); }}>{t("keys.add")}</Button>
        </div>
      </Section>
      <Section icon={ArrowRightLeft} tone="warn" title={t("keys.map")} subtitle={t("keys.mapInfo")}>
        {mapping.map(([physical, produces]) => (
          <div key={physical} className="flex items-center gap-3 border-t border-border py-1.5">
            <span className="flex-1">{keyName(physical)} → {keyName(produces)}</span>
            <Button variant="link" onClick={() => setMapping(mapping.filter((m) => m[0] !== physical))}>{t("keys.remove")}</Button>
          </div>
        ))}
        <div className="flex flex-wrap items-center gap-2 border-t border-border py-2">
          <select value={from} className={control} aria-label={t("keys.from")} onChange={(e) => setFrom(Number(e.target.value))}>
            {view.keys.filter((k) => k[1] !== 0).map(([name, code]) => <option key={code} value={code}>{name}</option>)}
          </select>
          <span>→</span>
          <select value={to} className={control} aria-label={t("keys.to")} onChange={(e) => setTo(Number(e.target.value))}>
            {view.keys.map(([name, code]) => <option key={code} value={code}>{name}</option>)}
          </select>
          <Button onClick={() => setMapping([...mapping.filter((m) => m[0] !== from), [from, to]])}>{t("keys.add")}</Button>
        </div>
        <div className="flex gap-2">
          <Button variant="primary" disabled={!mapping.length} onClick={() => setAsking("apply")}>{t("keys.applyMap")}</Button>
          <Button disabled={view.mapping === null} onClick={() => setAsking("clear")}>{t("keys.clearMap")}</Button>
        </div>
      </Section>
      <Alert>{t("keys.fn")}</Alert>
      <Dialog open={asking !== null} onClose={() => setAsking(null)} title={t(asking === "clear" ? "keys.clearMap" : "keys.applyMap")}>
        {asking === "apply" && <div>{mapping.map(([a, b]) => <div key={a}>{keyName(a)} → {keyName(b)}</div>)}</div>}
        <p className="text-muted">{t("keys.confirm")}</p>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setAsking(null)}>{t("clean.cancel")}</Button>
          <Button variant="primary" onClick={applyMap}>{t("changes.apply")}</Button>
        </div>
      </Dialog>
    </div>
  );
}
