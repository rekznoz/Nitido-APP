import { useCallback, useEffect, useState } from "react";
import { ApplyDialog, useDescribe } from "../components/changes";
import { Button, Card, Switch } from "../components/ui";
import { api, type Change, type PrivacyItem } from "../lib/api";
import { useStore, useT } from "../lib/store";

export default function Personalize() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [items, setItems] = useState<PrivacyItem[]>();
  const [changes, setChanges] = useState<Change[] | null>(null);
  const describe = useDescribe(items ?? [], [], []);

  const refresh = useCallback(() => { api.listPrivacy().then((all) => setItems(all.filter((i) => i.category.startsWith("look-")))).catch(fail); }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  if (!items) return <p className="text-muted">{t("loading")}</p>;

  return (
    <div className="flex flex-col gap-3">
      <p className="text-muted">{t("look.intro")}</p>
      {[...new Set(items.map((i) => i.category))].map((category) => (
        <Card key={category}>
          <h3 className="mb-1 font-semibold">{t(`look.${category}` as "look.look-theme")}</h3>
          {items.filter((i) => i.category === category).map((item) => (
            <div key={item.id} className="flex items-start gap-3 border-t border-border py-2">
              <div className="min-w-0 flex-1">
                <div className="font-semibold">{item.name[language]}</div>
                <div className="text-muted">{item.description[language]} {!["Ninguna.", "None."].includes(item.effect[language]) && item.effect[language]}</div>
                {!item.compatible && <div className="text-xs text-muted">{t("privacy.incompatible")}</div>}
              </div>
              <Switch label={item.name[language]} checked={item.private === true} disabled={!item.compatible || item.private === null}
                onChange={(on) => setChanges([{ privacy: { id: item.id, private: on } }])} />
            </div>
          ))}
        </Card>
      ))}
      <Card>
        <h3 className="mb-1 font-semibold">{t("look.windows")}</h3>
        <div className="flex flex-wrap gap-2">
          {(["defaultApps", "desktops", "effects", "notifications"] as const).map((tool) => (
            <Button key={tool} onClick={() => api.openWindowsTool(tool).catch(fail)}>{t(`look.${tool}`)}</Button>
          ))}
        </div>
      </Card>
      <ApplyDialog changes={changes} describe={describe} onClose={() => setChanges(null)} onDone={refresh} />
    </div>
  );
}
