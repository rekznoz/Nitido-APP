import { listen } from "@tauri-apps/api/event";
import { Code2, ExternalLink, Globe, Monitor, Package, Play, ScanSearch, Settings2, Trash2, X, FlaskConical, type LucideIcon } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { Donut, series } from "../components/chart";
import { Alert, Badge, Button, Card, Checkbox, Dialog, Loading, Section, type Tone } from "../components/ui";
import { api, type FoundFile, type RuleResult, type ScanResult } from "../lib/api";
import { size } from "../lib/format";
import { canClean, defaultChoice, toRequest, totals, type Choice } from "../lib/selection";
import { useStore, useT } from "../lib/store";

const PAGE = 100;
const categories = ["system", "browsers", "apps", "graphics", "developer"] as const;
const categoryIcon: Record<(typeof categories)[number], LucideIcon> = { system: Settings2, browsers: Globe, apps: Package, graphics: Monitor, developer: Code2 };
const riskTone: Record<string, Tone> = { low: "good", medium: "warn", high: "bad" };

function toggled(set: Set<string>, value: string, on: boolean) {
  const next = new Set(set);
  if (on) next.add(value); else next.delete(value);
  return next;
}

export default function Cleanup() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [scan, setScan] = useState<ScanResult>();
  const [choice, setChoice] = useState<Choice>();
  const [busy, setBusy] = useState<"scan" | "clean" | null>(null);
  const [progress, setProgress] = useState({ done: 0, total: 0 });
  const [message, setMessage] = useState("");
  const [confirming, setConfirming] = useState(false);
  const [viewing, setViewing] = useState<RuleResult>();
  const [files, setFiles] = useState<FoundFile[]>([]);

  useEffect(() => {
    const stop = listen<{ done: number; total: number }>("scan-progress", (e) => setProgress(e.payload));
    return () => { stop.then((unlisten) => unlisten()); };
  }, []);

  async function runScan(keepMessage = false) {
    setBusy("scan");
    setProgress({ done: 0, total: 0 });
    if (!keepMessage) setMessage("");
    setScan(undefined);
    try {
      const result = await api.scan();
      setScan(result);
      setChoice(defaultChoice(result));
    } catch (error) {
      if (String(error) !== "cancelled") fail(error);
    } finally {
      setBusy(null);
    }
  }

  async function runClean(dryRun: boolean) {
    if (!scan || !choice) return;
    setConfirming(false);
    setBusy("clean");
    try {
      const { selection, drives } = toRequest(scan, choice);
      const report = await api.clean(scan.id, selection, drives, dryRun);
      setMessage(t(dryRun ? "clean.simulated" : "clean.done",
        { size: size(report.bytes, language), n: report.deleted, skipped: report.skipped }));
      // The files changed, so a new preview is required before cleaning again.
      if (!dryRun) await runScan(true);
    } catch (error) {
      fail(error);
      setScan(undefined);
    } finally {
      setBusy(null);
    }
  }

  async function loadFiles(rule: RuleResult, offset: number) {
    if (!scan) return;
    try {
      const next = await api.scanFiles(scan.id, rule.id, offset, PAGE);
      setFiles((old) => (offset === 0 ? next : [...old, ...next]));
      setViewing(rule);
    } catch (error) {
      fail(error);
    }
  }

  function exclude(ruleId: string, file: FoundFile, excluded: boolean) {
    setChoice((old) => {
      if (!old) return old;
      const forRule = { ...old.excluded[ruleId] };
      if (excluded) forRule[file.index] = file.size; else delete forRule[file.index];
      return { ...old, excluded: { ...old.excluded, [ruleId]: forRule } };
    });
  }

  const selected = scan && choice ? totals(scan, choice) : { items: 0, bytes: 0 };
  const nothing = busy !== null || selected.items === 0;

  const row = (key: string, label: string, detail: string, summary: ReactNode, checked: boolean, enabled: boolean,
    change: (on: boolean) => void, extra?: RuleResult) => (
    <li key={key} className="flex gap-3 border-t border-border py-3 first:border-t-0">
      <Checkbox label={label} checked={checked} disabled={!enabled || busy !== null} onChange={change} />
      <div className="min-w-0 flex-1">
        <div className="font-semibold">{label}</div>
        <div className="text-muted">{detail}</div>
        {extra && extra.folders.map((f) => <div key={f} className="truncate text-xs text-muted" title={f}>{f}</div>)}
        {extra && extra.files > 0 && <Button variant="link" onClick={() => loadFiles(extra, 0)}>{t("clean.details")}</Button>}
      </div>
      <div className="flex shrink-0 flex-col items-end gap-1">{summary}</div>
    </li>
  );

  const parts = scan ? [
    ...categories.map((category, index) => ({
      name: t(`cat.${category}`), color: series[index],
      value: scan.rules.filter((r) => r.category === category).reduce((sum, r) => sum + r.bytes, 0),
    })),
    { name: t("cat.bin"), color: series[5], value: scan.bins.reduce((sum, b) => sum + b.bytes, 0) },
  ] : [];
  const found = parts.reduce((sum, p) => sum + p.value, 0);

  return (
    <div className="flex flex-col gap-4">
      {message && <Alert tone="good">{message}</Alert>}

      <div className="sticky -top-6 z-10 flex flex-wrap items-center gap-2 bg-bg py-2">
        <Button variant={scan ? "outline" : "primary"} onClick={() => runScan()} disabled={busy !== null}><ScanSearch size={15} />{t("clean.scan")}</Button>
        <Button onClick={() => runClean(true)} disabled={nothing}><FlaskConical size={15} />{t("clean.simulate")}</Button>
        <Button variant="primary" onClick={() => setConfirming(true)} disabled={nothing}><Play size={15} />{t("clean.run")}</Button>
        {busy && <Button onClick={() => api.cancel().catch(fail)}><X size={15} />{t("clean.cancel")}</Button>}
        <span aria-live="polite" className="ml-auto font-semibold">
          {busy === "scan" ? t("clean.scanning", progress)
            : busy === "clean" ? t("clean.working")
              : scan ? t("clean.selected", { size: size(selected.bytes, language) }) : ""}
        </span>
      </div>

      {busy === "scan" && <Loading label={t("clean.scanning", progress)} />}
      {!scan && busy === null && <Alert>{t("clean.intro")}</Alert>}

      {scan && found > 0 && (
        <Card>
          <Donut parts={parts} total={size(found, language)} caption={t("clean.found")} format={(v) => size(v, language)} />
        </Card>
      )}

      {scan && choice && categories.map((category) => {
        const rules = scan.rules.filter((r) => r.category === category);
        if (!rules.length) return null;
        return (
          <Section key={category} icon={categoryIcon[category]} title={t(`cat.${category}`)}>
            <ul>
              {rules.map((rule) => row(rule.id, rule.name[language], rule.info[language],
                <>
                  <span className="font-semibold tabular-nums">{rule.files === 0 ? "—" : size(rule.bytes, language)}</span>
                  <Badge tone={riskTone[rule.risk] ?? "neutral"}>{t(`risk.${rule.risk}`)}</Badge>
                  {rule.needsAdmin ? <Badge tone="info">{t("clean.needsAdmin")}</Badge>
                    : rule.blockedBy ? <Badge tone="warn">{t("clean.blocked", { name: rule.blockedBy })}</Badge>
                      : <span className="text-xs text-muted">{rule.files === 0 ? t("clean.nothing") : t("clean.files", { n: rule.files, size: size(rule.bytes, language) })}</span>}
                </>,
                choice.rules.has(rule.id), canClean(rule),
                (on) => setChoice({ ...choice, rules: toggled(choice.rules, rule.id, on) }), rule))}
            </ul>
          </Section>
        );
      })}

      {scan && choice && scan.bins.length > 0 && (
        <Section icon={Trash2} title={t("cat.bin")}>
          <ul>
            {scan.bins.map((bin) => row(bin.drive, t("clean.bin", { drive: bin.drive }), t("clean.binInfo"),
              <span className="font-semibold tabular-nums">{t("clean.files", { n: bin.items, size: size(bin.bytes, language) })}</span>,
              choice.drives.has(bin.drive), true,
              (on) => setChoice({ ...choice, drives: toggled(choice.drives, bin.drive, on) })))}
          </ul>
        </Section>
      )}

      <Section icon={ExternalLink} tone="info" title={t("clean.windows")} subtitle={t("clean.windowsHint")}>
        <div className="flex flex-wrap gap-2">
          <Button onClick={() => api.openWindowsTool("storage").catch(fail)}>{t("clean.storage")}</Button>
          <Button onClick={() => api.openWindowsTool("cleanmgr").catch(fail)}>{t("clean.cleanmgr")}</Button>
        </div>
      </Section>

      <Dialog open={confirming} onClose={() => setConfirming(false)} title={t("clean.confirmTitle")}>
        <p>{t("clean.confirmBody", { n: selected.items, size: size(selected.bytes, language) })}</p>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setConfirming(false)}>{t("clean.cancel")}</Button>
          <Button variant="primary" onClick={() => runClean(false)}>{t("clean.run")}</Button>
        </div>
      </Dialog>

      <Dialog open={!!viewing} onClose={() => setViewing(undefined)} title={viewing?.name[language] ?? ""}>
        <div className="min-h-0 overflow-auto">
          {viewing && choice && files.map((file) => (
            <div key={file.index} className="flex items-start gap-3 border-t border-border py-1.5">
              <Checkbox label={file.path} checked={choice.excluded[viewing.id]?.[file.index] === undefined}
                onChange={(on) => exclude(viewing.id, file, !on)} />
              <span className="min-w-0 flex-1 break-all text-xs">{file.path}</span>
              <span className="shrink-0 tabular-nums">{size(file.size, language)}</span>
            </div>
          ))}
        </div>
        <div className="flex justify-end gap-2">
          {viewing && files.length < viewing.files && <Button onClick={() => loadFiles(viewing, files.length)}>{t("clean.more")}</Button>}
          <Button variant="primary" onClick={() => setViewing(undefined)}>{t("clean.close")}</Button>
        </div>
      </Dialog>
    </div>
  );
}
