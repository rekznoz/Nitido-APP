import { useCallback, useEffect, useState } from "react";
import { ApplyDialog, useDescribe } from "../components/changes";
import { Card, cn, Switch } from "../components/ui";
import { api, type Change, type PrivacyItem } from "../lib/api";
import { useStore, useT } from "../lib/store";

export default function Privacy() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [items, setItems] = useState<PrivacyItem[]>();
  const [changes, setChanges] = useState<Change[] | null>(null);
  const describe = useDescribe(items ?? [], [], []);

  const refresh = useCallback(() => { api.listPrivacy().then((all) => setItems(all.filter((i) => !i.category.startsWith("look-")))).catch(fail); }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  if (!items) return <p className="text-muted">{t("loading")}</p>;

  const categories = [...new Set(items.map((i) => i.category))];
  return (
    <div className="flex flex-col gap-3">
      <p className="text-muted">{t("privacy.intro")}</p>
      {categories.map((category) => (
        <Card key={category}>
          <h3 className="mb-1 font-semibold">{t(`privacy.${category}` as "privacy.ads")}</h3>
          {items.filter((i) => i.category === category).map((item) => (
            <div key={item.id} className="flex items-start gap-3 border-t border-border py-2">
              <div className="min-w-0 flex-1">
                <div className="font-semibold">{item.name[language]}</div>
                <div>{item.description[language]}</div>
                <div className={cn("text-xs", item.private ? "text-accent" : "text-muted")}>
                  {[
                    !item.compatible ? t("privacy.incompatible") : item.private === null ? t("privacy.unreadable") : t(item.private ? "privacy.applied" : "privacy.notApplied"),
                    item.needsAdmin && t("startup.admin"),
                    item.restart && t("privacy.restart"),
                    item.risk === "medium" && t("privacy.mediumRisk"),
                  ].filter(Boolean).join(" · ")}
                </div>
                <details className="text-xs text-muted">
                  <summary className="cursor-pointer">{t("privacy.details")}</summary>
                  <div>{t("privacy.affects")}: {item.affects[language]}</div>
                  <div>{t("privacy.effect")}: {item.effect[language]}</div>
                  <div>{item.source[language]}</div>
                  {item.method.map((line) => <div key={line} className="break-all font-mono">{line}</div>)}
                </details>
              </div>
              <Switch label={item.name[language]} checked={item.private === true} disabled={!item.compatible || item.private === null}
                onChange={(on) => setChanges([{ privacy: { id: item.id, private: on } }])} />
            </div>
          ))}
        </Card>
      ))}
      <ApplyDialog changes={changes} describe={describe} onClose={() => setChanges(null)} onDone={refresh} />
    </div>
  );
}
