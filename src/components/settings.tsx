// Windows settings shown by the state they are in, not by whether "the measure" is applied.
import { RotateCcw, ShieldCheck, ShieldEllipsis, type LucideIcon } from "lucide-react";
import type { PrivacyItem } from "../lib/api";
import { useStore, useT } from "../lib/store";
import { Badge, Choice, cn } from "./ui";

export function SettingRow({ item, onChange, privacy }:
  { item: PrivacyItem; onChange: (apply: boolean) => void; privacy?: boolean }) {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const usable = item.compatible && item.private !== null;
  const Icon: LucideIcon = item.private ? ShieldCheck : ShieldEllipsis;
  return (
    <li className="flex flex-wrap items-start gap-3 border-t border-border py-3 first:border-t-0">
      {privacy && <Icon size={20} aria-hidden className={cn("mt-0.5 shrink-0", item.private ? "text-good" : "text-warn")} />}
      <div className="min-w-56 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="font-semibold">{item.name[language]}</span>
          {!item.compatible && <Badge>{t("privacy.incompatible")}</Badge>}
          {item.compatible && item.private === null && <Badge tone="bad">{t("privacy.unreadable")}</Badge>}
          {item.needsAdmin && <Badge tone="info">{t("badge.admin")}</Badge>}
          {item.restart && <Badge tone="info" icon={RotateCcw}>{t("badge.restart")}</Badge>}
          {item.risk === "medium" && <Badge tone="warn">{t("privacy.mediumRisk")}</Badge>}
        </div>
        <p className="text-muted">
          <span className="text-fg">{t("state.with", { state: item.applied[language] })}</span> {item.description[language]}
        </p>
        {privacy && (
          <details className="mt-1 text-xs text-muted">
            <summary className="w-fit cursor-pointer text-accent">{t("privacy.details")}</summary>
            <div className="mt-1 space-y-0.5 rounded-lg bg-surface-2 p-3">
              <div><b>{t("privacy.affects")}:</b> {item.affects[language]}</div>
              <div><b>{t("privacy.effect")}:</b> {item.effect[language]}</div>
              <div>{item.source[language]}</div>
              {item.method.map((line) => <div key={line} className="break-all font-mono">{line}</div>)}
            </div>
          </details>
        )}
      </div>
      <Choice label={item.name[language]} disabled={!usable}
        value={usable ? (item.private ? "applied" : "normal") : null}
        options={[{ id: "normal", label: item.normal[language] }, { id: "applied", label: item.applied[language] }]}
        onChange={(id) => onChange(id === "applied")} />
    </li>
  );
}
