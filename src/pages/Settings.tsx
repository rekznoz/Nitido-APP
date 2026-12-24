import { Lock, SlidersHorizontal } from "lucide-react";
import type { ReactNode } from "react";
import { Alert, Section } from "../components/ui";
import type { Theme } from "../lib/api";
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
    <Alert tone="good"><span className="inline-flex items-center gap-2"><Lock size={14} />{t("settings.privacy")}</span></Alert>
    </div>
  );
}
