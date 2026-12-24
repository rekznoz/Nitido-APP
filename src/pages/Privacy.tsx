import { AppWindow, BarChart3, Globe, Keyboard, Lock, Megaphone, Newspaper, Radar, Search, Sparkles, type LucideIcon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { ApplyDialog, useDescribe } from "../components/changes";
import { Ring } from "../components/chart";
import { SettingRow } from "../components/settings";
import { Card, Loading, Meter, Section, Tabs } from "../components/ui";
import { api, type Change, type PrivacyItem } from "../lib/api";
import { useStore, useT } from "../lib/store";

const icons: Record<string, LucideIcon> = {
  diagnostics: BarChart3, ads: Megaphone, tracking: Radar, search: Search, content: Newspaper,
  edge: Globe, input: Keyboard, permissions: Lock, apps: AppWindow, ai: Sparkles,
};

export default function Privacy() {
  const t = useT();
  const fail = useStore((s) => s.fail);
  const [items, setItems] = useState<PrivacyItem[]>();
  const [changes, setChanges] = useState<Change[] | null>(null);
  const [filter, setFilter] = useState<"all" | "open" | "applied">("all");
  const describe = useDescribe(items ?? [], [], []);

  const refresh = useCallback(() => { api.listPrivacy().then((all) => setItems(all.filter((i) => !i.category.startsWith("look-")))).catch(fail); }, [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  if (!items) return <Loading label={t("loading")} />;

  const usable = items.filter((i) => i.compatible && i.private !== null);
  const applied = usable.filter((i) => i.private).length;
  const categories = [...new Set(items.map((i) => i.category))];
  const name = (category: string) => t(`privacy.${category}` as "privacy.ads");
  const shown = (i: PrivacyItem) => filter === "all" || (filter === "applied" ? i.private === true : i.compatible && i.private === false);

  return (
    <div className="flex flex-col gap-4">
      <Card className="flex flex-wrap items-center gap-6">
        <Ring value={(100 * applied) / Math.max(1, usable.length)} color="var(--good)" label={t("privacy.summary", { n: applied, total: usable.length })} />
        <div className="grid min-w-72 flex-1 gap-x-6 gap-y-2 sm:grid-cols-2">
          {categories.filter((c) => usable.some((i) => i.category === c)).map((category) => {
            const mine = usable.filter((i) => i.category === category);
            const done = mine.filter((i) => i.private).length;
            return (
              <div key={category}>
                <div className="mb-1 flex justify-between gap-2"><span className="truncate">{name(category)}</span><span className="tabular-nums text-muted">{done}/{mine.length}</span></div>
                <Meter value={(100 * done) / Math.max(1, mine.length)} label={name(category)} color="var(--good)" />
              </div>
            );
          })}
        </div>
      </Card>
      <p className="text-muted">{t("privacy.intro")}</p>
      <Tabs value={filter} onChange={setFilter} options={[
        { id: "all", label: t("filter.all"), count: items.length },
        { id: "open", label: t("filter.open"), count: usable.length - applied },
        { id: "applied", label: t("filter.applied"), count: applied },
      ]} />
      {categories.map((category) => {
        const rows = items.filter((i) => i.category === category && shown(i));
        return rows.length === 0 ? null : (
          <Section key={category} icon={icons[category]} title={name(category)}>
            <ul>{rows.map((item) => <SettingRow key={item.id} item={item} privacy onChange={(apply) => setChanges([{ privacy: { id: item.id, private: apply } }])} />)}</ul>
          </Section>
        );
      })}
      <ApplyDialog changes={changes} describe={describe} onClose={() => setChanges(null)} onDone={refresh} />
    </div>
  );
}
