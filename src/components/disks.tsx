import { HardDrive } from "lucide-react";
import { type DiskHealth } from "../lib/api";
import { size } from "../lib/format";
import { useStore, useT } from "../lib/store";
import { Alert, Badge, Card, IconChip, Meter, type Tone } from "./ui";

const tones: Record<DiskHealth["verdict"], Tone> = { good: "good", watch: "warn", risk: "bad", unknown: "neutral" };
/** Attributes with a meaning shared by most makers; the rest are listed by number. */
const named = [1, 3, 4, 5, 7, 9, 10, 12, 192, 193, 194, 196, 197, 198, 199, 231, 241, 242];

export function DiskCard({ disk }: { disk: DiskHealth }) {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const facts: [string, string][] = [
    [t("smart.temperature"), disk.temperature === null ? "—" : `${disk.temperature} °C`],
    [t("smart.hours"), disk.hours === null ? "—" : disk.hours.toLocaleString(language)],
    [t("smart.cycles"), disk.powerCycles === null ? "—" : disk.powerCycles.toLocaleString(language)],
  ];
  return (
    <Card className="flex flex-col gap-3">
      <div className="flex items-start gap-3">
        <IconChip icon={HardDrive} tone={tones[disk.verdict]} />
        <div className="min-w-0 flex-1">
          <h3 className="font-semibold">{disk.letters.length ? `${disk.letters.join(" ")} · ` : ""}{disk.name}</h3>
          <p className="text-muted">{[disk.media === "unknown" ? "" : disk.media.toUpperCase(), disk.bus === "other" ? "" : disk.bus.toUpperCase(), size(disk.bytes, language)].filter(Boolean).join(" · ")}</p>
        </div>
        <Badge tone={tones[disk.verdict]}>{t(`smart.${disk.verdict}`)}</Badge>
      </div>

      {disk.findings.map((f) => (
        <Alert key={f.code} tone={f.serious ? "bad" : "warn"}>{t(`smart.f.${f.code}`, { n: f.count.toLocaleString(language) })}</Alert>
      ))}

      <dl className="grid grid-cols-3 gap-2">
        {facts.map(([name, value]) => (
          <div key={name} className="rounded-xl bg-surface-2 px-3 py-2"><dt className="text-xs text-muted">{name}</dt><dd className="font-semibold tabular-nums">{value}</dd></div>
        ))}
      </dl>

      {disk.lifeLeft !== null && (
        <div>
          <div className="mb-1 flex justify-between text-xs text-muted"><span>{t("smart.life")}</span><span>{disk.lifeLeft} %</span></div>
          <Meter value={disk.lifeLeft} label={t("smart.life")} color={disk.lifeLeft > 30 ? "var(--good)" : disk.lifeLeft > 10 ? "var(--warn)" : "var(--bad)"} />
        </div>
      )}

      {disk.attributes.length > 0 && (
        <details>
          <summary className="cursor-pointer text-xs text-accent">{t("smart.attributes")}</summary>
          <table className="mt-2 w-full text-xs tabular-nums">
            <thead className="text-muted"><tr><th className="text-left font-normal">SMART</th><th className="text-right font-normal">{t("smart.value")}</th><th className="text-right font-normal">{t("smart.worst")}</th><th className="text-right font-normal">{t("smart.raw")}</th></tr></thead>
            <tbody>
              {disk.attributes.map((a) => (
                <tr key={a.id} className="border-t border-border">
                  <td>{a.id}{named.includes(a.id) ? ` · ${t(`smart.a.${a.id}` as "smart.a.5")}` : ""}</td>
                  <td className="text-right">{a.value}</td><td className="text-right">{a.worst}</td><td className="text-right">{a.raw}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </details>
      )}
    </Card>
  );
}
