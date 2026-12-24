import { Bell, ExternalLink, FolderOpen, PanelBottom, Settings2, SunMoon, type LucideIcon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { ApplyDialog, useDescribe } from "../components/changes";
import { SettingRow } from "../components/settings";
import { Button, Loading, Section } from "../components/ui";
import { api, type Change, type PrivacyItem } from "../lib/api";
import { useStore, useT } from "../lib/store";

const icons: Record<string, LucideIcon> = { "look-theme": SunMoon, "look-taskbar": PanelBottom, "look-explorer": FolderOpen, "look-notifications": Bell };

export default function Personalize() {
  const t = useT();
  const fail = useStore((s) => s.fail);
  const [items, setItems] = useState<PrivacyItem[]>();
  const [changes, setChanges] = useState<Change[] | null>(null);
  const describe = useDescribe(items ?? [], [], []);

  const refresh = useCallback(() => { api.listPrivacy().then((all) => setItems(all.filter((i) => i.category.startsWith("look-")))).catch(fail); }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  if (!items) return <Loading label={t("loading")} />;

  return (
    <div className="flex flex-col gap-4">
      {[...new Set(items.map((i) => i.category))].map((category) => (
        <Section key={category} icon={icons[category]} title={t(`look.${category}` as "look.look-theme")}>
          <ul>
            {items.filter((i) => i.category === category).map((item) =>
              <SettingRow key={item.id} item={item} onChange={(apply) => setChanges([{ privacy: { id: item.id, private: apply } }])} />)}
          </ul>
        </Section>
      ))}
      <Section icon={Settings2} title={t("look.windows")}>
        <div className="flex flex-wrap gap-2">
          {(["defaultApps", "desktops", "effects", "notifications"] as const).map((tool) => (
            <Button key={tool} onClick={() => api.openWindowsTool(tool).catch(fail)}><ExternalLink size={14} />{t(`look.${tool}`)}</Button>
          ))}
        </div>
      </Section>
      <ApplyDialog changes={changes} describe={describe} onClose={() => setChanges(null)} onDone={refresh} />
    </div>
  );
}
