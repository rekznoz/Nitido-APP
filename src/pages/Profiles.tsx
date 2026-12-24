import { BatteryMedium, Code2, Copy, Gamepad2, Scale, ShieldCheck, ShieldHalf, SlidersHorizontal, Trash2, UserRound, type LucideIcon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { ApplyDialog, useDescribe } from "../components/changes";
import { Alert, Badge, Button, Card, cn, IconChip, Loading, Meter } from "../components/ui";
import { api, type Change, type PowerScheme, type PrivacyItem, type Profile, type ProfileView, type Service } from "../lib/api";
import { useStore, useT } from "../lib/store";

const control = "field";

const icons: Record<string, LucideIcon> = { safe: ShieldCheck, balanced: Scale, privacy: ShieldHalf, gaming: Gamepad2, development: Code2, laptop: BatteryMedium, advanced: SlidersHorizontal };

export default function Profiles() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [data, setData] = useState<{ profiles: ProfileView[]; privacy: PrivacyItem[]; services: Service[]; schemes: PowerScheme[] }>();
  const [changes, setChanges] = useState<Change[] | null>(null);
  const [name, setName] = useState("");
  const [imported, setImported] = useState("");
  const [message, setMessage] = useState("");
  const describe = useDescribe(data?.privacy ?? [], data?.services ?? [], data?.schemes ?? []);

  const refresh = useCallback(() => {
    Promise.all([api.listProfiles(), api.listPrivacy(), api.listServices(), api.powerSchemes()])
      .then(([profiles, privacy, services, schemes]) => setData({ profiles, privacy, services, schemes }))
      .catch(fail);
  }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  if (!data) return <Loading label={t("loading")} />;

  /** What is applied on this computer right now, as a new profile. */
  const fromCurrent = (): Change[] => [
    ...data.privacy.filter((p) => p.compatible && p.private).map((p) => ({ privacy: { id: p.id, private: true } })),
    ...data.schemes.filter((s) => s.active).map((s) => ({ power: { scheme: s.id } })),
  ];
  const save = (profile: Profile) => api.saveProfile(profile)
    .then(() => { setName(""); setImported(""); setMessage(t("profiles.saved")); refresh(); }).catch(fail);

  function importProfile() {
    try {
      save(JSON.parse(imported) as Profile);
    } catch {
      fail(t("profiles.badJson"));
    }
  }

  return (
    <div className="flex flex-col gap-3">
      <p className="text-muted">{t("profiles.intro")}</p>
      {message && <Alert tone="good">{message}</Alert>}
      <div className="grid gap-3 md:grid-cols-2">
        {data.profiles.map(({ profile, custom, pending }) => {
          const done = profile.changes.length - pending.length;
          return (
            <Card key={profile.id} className="flex flex-col gap-3">
              <div className="flex items-start gap-3">
                <IconChip icon={icons[profile.id] ?? UserRound} />
                <div className="min-w-0 flex-1">
                  <h3 className="font-semibold">{profile.name[language]}</h3>
                  <p className="text-muted">{profile.info[language]}</p>
                </div>
                {!pending.length && <Badge tone="good">{t("profiles.done")}</Badge>}
              </div>
              <div className="mt-auto">
                <div className="mb-1 text-xs text-muted">{t("profiles.progress", { n: done, total: profile.changes.length })}</div>
                <Meter value={(100 * done) / Math.max(1, profile.changes.length)} label={profile.name[language]} color="var(--good)" />
              </div>
              <div className="flex items-center gap-4">
                <Button variant="primary" disabled={!pending.length} onClick={() => setChanges(pending)}>{t("profiles.review")}</Button>
                <Button variant="link" onClick={() => navigator.clipboard.writeText(JSON.stringify(profile, null, 2)).then(() => setMessage(t("profiles.copied"))).catch(fail)}><Copy size={13} />{t("profiles.export")}</Button>
                {custom && <Button variant="link" onClick={() => api.deleteProfile(profile.id).then(refresh).catch(fail)}><Trash2 size={13} />{t("profiles.delete")}</Button>}
              </div>
            </Card>
          );
        })}
      </div>
      <Card>
        <h3 className="mb-1 font-semibold">{t("profiles.own")}</h3>
        <div className="flex flex-wrap gap-2">
          <input value={name} maxLength={60} onChange={(e) => setName(e.target.value)} placeholder={t("profiles.name")} aria-label={t("profiles.name")} className={cn(control, "min-w-56 flex-1")} />
          <Button disabled={!name.trim() || !fromCurrent().length}
            onClick={() => save({ id: "", name: { es: name, en: name }, info: { es: "Creado con los ajustes actuales.", en: "Created from the current settings." }, changes: fromCurrent() })}>
            {t("profiles.save")}
          </Button>
        </div>
        <textarea value={imported} onChange={(e) => setImported(e.target.value)} rows={3} placeholder={t("profiles.paste")} aria-label={t("profiles.paste")} className={cn(control, "mt-2 w-full font-mono text-xs")} />
        <Button disabled={!imported.trim()} onClick={importProfile}>{t("profiles.import")}</Button>
      </Card>
      <ApplyDialog changes={changes} describe={describe} onClose={() => setChanges(null)} onDone={refresh} />
    </div>
  );
}
