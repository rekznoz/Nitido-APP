import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { Button, Card, Checkbox, Dialog } from "../components/ui";
import { api, type FoundFile, type RuleResult, type ScanResult } from "../lib/api";
import { size } from "../lib/format";
import { canClean, defaultChoice, toRequest, totals, type Choice } from "../lib/selection";
import { useStore, useT } from "../lib/store";

const PAGE = 100;
const categories = ["system", "browsers", "apps", "graphics", "developer"] as const;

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

  const row = (key: string, label: string, detail: string, summary: string, checked: boolean, enabled: boolean,
    change: (on: boolean) => void, extra?: RuleResult) => (
    <Card key={key} className="flex gap-3">
      <Checkbox label={label} checked={checked} disabled={!enabled || busy !== null} onChange={change} />
      <div className="min-w-0">
        <div className="font-semibold">{label}</div>
        <div className="text-muted">{detail}</div>
        <div>{summary}</div>
        {extra && extra.folders.map((f) => <div key={f} className="truncate text-xs text-muted" title={f}>{f}</div>)}
        {extra && extra.files > 0 && <Button variant="link" onClick={() => loadFiles(extra, 0)}>{t("clean.details")}</Button>}
      </div>
    </Card>
  );

  return (
    <div className="flex flex-col gap-3">
      <p className="text-muted">{t("clean.intro")}</p>
      {message && <div role="status" className="rounded-md border border-accent/50 bg-accent/10 p-3">{message}</div>}

      <div className="sticky -top-6 z-10 flex flex-wrap items-center gap-2 bg-bg py-2">
        <Button onClick={() => runScan()} disabled={busy !== null}>{t("clean.scan")}</Button>
        <Button onClick={() => runClean(true)} disabled={nothing}>{t("clean.simulate")}</Button>
        <Button variant="primary" onClick={() => setConfirming(true)} disabled={nothing}>{t("clean.run")}</Button>
        {busy && <Button onClick={() => api.cancel().catch(fail)}>{t("clean.cancel")}</Button>}
        <span aria-live="polite">
          {busy === "scan" ? t("clean.scanning", progress)
            : busy === "clean" ? t("clean.working")
              : scan ? t("clean.selected", { size: size(selected.bytes, language) }) : ""}
        </span>
      </div>

      {scan && choice && categories.map((category) => {
        const rules = scan.rules.filter((r) => r.category === category);
        if (!rules.length) return null;
        return (
          <div key={category} className="flex flex-col gap-2">
            <h2 className="mt-2 font-semibold text-muted">{t(`cat.${category}`)}</h2>
            {rules.map((rule) => row(rule.id, rule.name[language], rule.info[language],
              `${t(`risk.${rule.risk}`)} · ${rule.needsAdmin ? t("clean.needsAdmin")
                : rule.blockedBy ? t("clean.blocked", { name: rule.blockedBy })
                  : rule.files === 0 ? t("clean.nothing")
                    : t("clean.files", { n: rule.files, size: size(rule.bytes, language) })}`,
              choice.rules.has(rule.id), canClean(rule),
              (on) => setChoice({ ...choice, rules: toggled(choice.rules, rule.id, on) }), rule))}
          </div>
        );
      })}

      {scan && choice && scan.bins.length > 0 && (
        <div className="flex flex-col gap-2">
          <h2 className="mt-2 font-semibold text-muted">{t("cat.bin")}</h2>
          {scan.bins.map((bin) => row(bin.drive, t("clean.bin", { drive: bin.drive }), t("clean.binInfo"),
            t("clean.files", { n: bin.items, size: size(bin.bytes, language) }),
            choice.drives.has(bin.drive), true,
            (on) => setChoice({ ...choice, drives: toggled(choice.drives, bin.drive, on) })))}
        </div>
      )}

      <Card className="flex flex-col gap-2">
        <h2 className="font-semibold">{t("clean.windows")}</h2>
        <p className="text-muted">{t("clean.windowsHint")}</p>
        <div className="flex flex-wrap gap-2">
          <Button onClick={() => api.openWindowsTool("storage").catch(fail)}>{t("clean.storage")}</Button>
          <Button onClick={() => api.openWindowsTool("cleanmgr").catch(fail)}>{t("clean.cleanmgr")}</Button>
        </div>
      </Card>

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
