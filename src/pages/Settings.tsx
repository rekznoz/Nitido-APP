import { Bell, Lock, SlidersHorizontal } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { Alert, Button, Section, Switch } from "../components/ui";
import { api, type Theme } from "../lib/api";
import type { Language } from "../lib/i18n";
import { useStore, useT } from "../lib/store";

function Field({ label, value, onChange, children }:
  { label: string; value: string; onChange: (value: string) => void; children: ReactNode }) {
  return (
    <label className="flex items-center justify-between gap-4">
      <span>{label}</span>
      <select value={value} onChange={(e) => onChange(e.target.value)}
        className="field w-52">
        {children}
      </select>
    </label>
  );
}

export default function Settings() {
  const t = useT();
  const { settings, update, fail } = useStore();
  const change = (value: Parameters<typeof update>[0]) => update(value).catch(fail);

  const [startup, setStartup] = useState(false);
  useEffect(() => { api.startWithWindows().then(setStartup).catch(fail); }, [fail]);

  return (
    <div className="flex flex-col gap-4">
    <Section icon={SlidersHorizontal} title={t("settings.preferences")}>
    <div className="flex flex-col gap-4">
      <Field label={t("settings.language")} value={settings.language} onChange={(v) => change({ language: v as Language })}>
        <option value="es">Español</option><option value="en">English</option>
      </Field>
      <Field label={t("settings.theme")} value={settings.theme} onChange={(v) => change({ theme: v as Theme })}>
        {(["system", "light", "dark"] as const).map((v) => <option key={v} value={v}>{t(`settings.${v}`)}</option>)}
      </Field>
      <Field label={t("settings.refresh")} value={String(settings.refreshSeconds)} onChange={(v) => change({ refreshSeconds: Number(v) })}>
        {[1, 2, 5, 10].map((n) => <option key={n} value={n}>{t("settings.seconds", { n })}</option>)}
      </Field>
      </div>
    </Section>
    <Section icon={Bell} title={t("alerts.title")} subtitle={t("alerts.info")}>
      <div className="flex items-center justify-between gap-4 border-t border-border py-2.5">
        <span>{t("alerts.enable")}</span>
        <Switch label={t("alerts.enable")} checked={settings.alerts} onChange={(alerts) => change({ alerts })} />
      </div>
      <div className="flex items-center justify-between gap-4 border-t border-border py-2.5">
        <div>
          <div>{t("launch.startup")}</div>
          <div className="text-muted">{t("alerts.startup")}</div>
        </div>
        <Switch label={t("launch.startup")} checked={startup}
          onChange={(value) => api.setStartWithWindows(value).then(() => setStartup(value)).catch(fail)} />
      </div>
      <Button className="mt-2" onClick={() => api.testAlert().catch(fail)}><Bell size={15} />{t("alerts.test")}</Button>
    </Section>
    <Alert tone="good"><span className="inline-flex items-center gap-2"><Lock size={14} />{t("settings.privacy")}</span></Alert>
    </div>
  );
}
