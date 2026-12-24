import { listen } from "@tauri-apps/api/event";
import { File as FileIcon, Folder } from "lucide-react";
import { useEffect, useState } from "react";
import { ResponsiveContainer, Tooltip, Treemap } from "recharts";
import { Button, Card, Checkbox, cn, Dialog } from "../components/ui";
import { api, type DuplicateGroup, type FolderContents, type Slice, type StorageEntry, type StorageList, type StorageRoot, type StorageSummary } from "../lib/api";
import { size } from "../lib/format";
import { useStore, useT } from "../lib/store";

const tabs = ["explore", "large", "old", "duplicates", "empty", "types", "projects"] as const;
type Tab = (typeof tabs)[number];
const categories = ["video", "image", "audio", "document", "archive", "program", "code", "other"] as const;
type Category = (typeof categories)[number];
const control = "rounded-md border border-border bg-surface px-2 py-1.5";

interface Chosen { entry: StorageEntry; folder: boolean }

export default function Storage() {
  const t = useT();
  const locale = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [roots, setRoots] = useState<StorageRoot[]>([]);
  const [root, setRoot] = useState(0);
  const [summary, setSummary] = useState<StorageSummary>();
  const [busy, setBusy] = useState<"analyze" | "compare" | "recycle" | null>(null);
  const [walked, setWalked] = useState({ files: 0, bytes: 0 });
  const [tab, setTab] = useState<Tab>("explore");
  const [contents, setContents] = useState<FolderContents>();
  const [rows, setRows] = useState<StorageEntry[]>([]);
  const [emptyFolders, setEmptyFolders] = useState<StorageEntry[]>([]);
  const [category, setCategory] = useState<Category | "">("");
  const [groups, setGroups] = useState<DuplicateGroup[]>();
  const [chosen, setChosen] = useState(new Map<string, Chosen>());
  const [confirming, setConfirming] = useState(false);
  const [message, setMessage] = useState("");
  const [excluded, setExcluded] = useState<string[]>([]);

  const bytes = (value: number) => size(value, locale);
  const name = (label: string) => (label.includes(":") ? label : t(`store.${label}` as "store.profile"));

  useEffect(() => {
    api.storageRoots().then(setRoots).catch(fail);
    api.exclusions().then(setExcluded).catch(fail);
    const stop = listen<{ files: number; bytes: number }>("storage-progress", (e) => setWalked(e.payload));
    return () => { stop.then((unlisten) => unlisten()); };
  }, [fail]);

  const open = (id: number, folder: number) => api.storageFolder(id, folder).then(setContents).catch(fail);

  // Lists are asked for when their tab is shown.
  useEffect(() => {
    if (!summary) return;
    setRows([]);
    setEmptyFolders([]);
    const load = (list: StorageList, receive: (rows: StorageEntry[]) => void) =>
      api.storageList(summary.id, list, list === "large" && category ? category : null).then(receive).catch(fail);
    if (tab === "large" || tab === "old") load(tab, setRows);
    if (tab === "empty") { load("emptyFiles", setRows); load("emptyFolders", setEmptyFolders); }
  }, [summary, tab, category, fail]);

  async function analyze() {
    setBusy("analyze");
    setMessage("");
    setWalked({ files: 0, bytes: 0 });
    setSummary(undefined);
    setContents(undefined);
    setGroups(undefined);
    setChosen(new Map());
    try {
      const result = await api.analyzeStorage(root);
      setSummary(result);
      await open(result.id, 0);
    } catch (error) {
      if (String(error) !== "cancelled") fail(error);
    } finally {
      setBusy(null);
    }
  }

  async function findDuplicates() {
    if (!summary) return;
    setBusy("compare");
    setChosen(new Map());
    try {
      setGroups(await api.findDuplicates(summary.id));
    } catch (error) {
      if (String(error) !== "cancelled") fail(error);
    } finally {
      setBusy(null);
    }
  }

  async function recycle() {
    if (!summary) return;
    setConfirming(false);
    setBusy("recycle");
    const items = [...chosen.values()];
    try {
      const report = await api.recycleItems(summary.id,
        items.filter((i) => !i.folder).map((i) => i.entry.id), items.filter((i) => i.folder).map((i) => i.entry.id));
      setMessage(t("store.recycled", { n: report.files, size: bytes(report.bytes), skipped: report.skipped }));
      // What is gone leaves the lists; the sizes change with the next analysis.
      const gone = new Set(items.map((i) => i.entry.path));
      const left = (entries: StorageEntry[]) => entries.filter((e) => !gone.has(e.path) || report.skipped > 0);
      setRows(left);
      setEmptyFolders(left);
      setContents((old) => old && { ...old, files: left(old.files), folders: left(old.folders) });
      setGroups(undefined);
      setChosen(new Map());
    } catch (error) {
      fail(error);
    } finally {
      setBusy(null);
    }
  }

  async function exclude(entry: StorageEntry) {
    if (!summary) return;
    try {
      await api.excludeFolder(summary.id, entry.id);
      setExcluded(await api.exclusions());
      setMessage(t("store.excludedNow"));
    } catch (error) {
      fail(error);
    }
  }

  function choose(entry: StorageEntry, folder: boolean, on: boolean) {
    setChosen((old) => {
      const next = new Map(old);
      const key = `${folder ? "d" : "f"}${entry.id}`;
      if (on) next.set(key, { entry, folder }); else next.delete(key);
      return next;
    });
  }

  const line = (entry: StorageEntry, folder: boolean, options: { pick?: boolean; detail?: string; exclude?: boolean } = {}) => {
    const key = `${folder ? "d" : "f"}${entry.id}`;
    return (
      <div key={key} className="flex items-center gap-2 border-t border-border py-1.5">
        {options.pick !== false && (
          <Checkbox label={entry.path} disabled={!entry.removable || busy !== null} checked={chosen.has(key)}
            onChange={(on) => choose(entry, folder, on)} />
        )}
        {folder ? <Folder size={15} className="shrink-0 text-accent" /> : <FileIcon size={15} className="shrink-0 text-muted" />}
        <div className="min-w-0 flex-1">
          {folder && tab === "explore" ? (
            <button type="button" className="block max-w-full truncate text-left hover:underline" onClick={() => summary && open(summary.id, entry.id)}>{entry.name}</button>
          ) : <div className="truncate">{entry.name}</div>}
          <div className="truncate text-xs text-muted" title={entry.path}>{entry.path}</div>
          {(options.detail || entry.online) && <div className="text-xs text-muted">{entry.online ? t("store.online") : options.detail}</div>}
        </div>
        <span className="shrink-0 tabular-nums">{bytes(entry.size)}</span>
        <Button variant="link" onClick={() => summary && api.revealItem(summary.id, folder, entry.id).catch(fail)}>{t("store.open")}</Button>
        {options.exclude && <Button variant="link" onClick={() => exclude(entry)}>{t("store.exclude")}</Button>}
      </div>
    );
  };

  const list = (entries: StorageEntry[], folder: boolean, detail?: (e: StorageEntry) => string) =>
    entries.length ? entries.map((e) => line(e, folder, { detail: detail?.(e) })) : <p className="text-muted">{t("store.nothing")}</p>;

  const bars = (slices: Slice[], label: (key: string) => string) => slices.map((slice) => (
    <div key={slice.key} className="py-1">
      <div className="flex justify-between gap-2"><span>{label(slice.key)}</span><span className="tabular-nums text-muted">{bytes(slice.bytes)}</span></div>
      <div className="h-1.5 overflow-hidden rounded bg-border">
        <div className="h-full bg-accent" style={{ width: `${(100 * slice.bytes) / Math.max(1, slices[0].bytes)}%` }} />
      </div>
    </div>
  ));

  const picked = [...chosen.values()];
  const pickedBytes = picked.reduce((total, c) => total + (c.folder ? 0 : c.entry.size), 0);
  const map = contents?.folders.slice(0, 30).filter((f) => f.size > 0).map((f) => ({ name: f.name, size: f.size, id: f.id })) ?? [];

  return (
    <div className="flex flex-col gap-3">
      <p className="text-muted">{t("store.intro")}</p>
      <div className="flex flex-wrap items-center gap-2">
        <label className="flex items-center gap-2">{t("store.choose")}
          <select value={root} onChange={(e) => setRoot(Number(e.target.value))} className={control} disabled={busy !== null}>
            {roots.map((r, index) => <option key={r.path} value={index}>{name(r.label)}</option>)}
          </select>
        </label>
        <Button variant="primary" onClick={analyze} disabled={busy !== null || !roots.length}>{t("store.analyze")}</Button>
        {summary && <Button disabled={busy !== null} onClick={() => api.exportStorage(summary.id).then((path) => setMessage(t("store.exported", { path }))).catch(fail)}>{t("store.export")}</Button>}
        {(busy === "analyze" || busy === "compare") && <Button onClick={() => api.cancel().catch(fail)}>{t("clean.cancel")}</Button>}
        <span aria-live="polite">
          {busy === "analyze" ? t("store.walking", { files: walked.files.toLocaleString(locale), size: bytes(walked.bytes) })
            : busy === "compare" ? t("store.comparing") : busy === "recycle" ? t("clean.working") : ""}
        </span>
      </div>

      {message && <div role="status" className="break-all rounded-md border border-accent/50 bg-accent/10 p-3">{message}</div>}

      {summary && (
        <>
          <p>
            {t("store.total", { size: bytes(summary.size), files: summary.files.toLocaleString(locale) })}
            {summary.unreadable > 0 && <span className="text-muted"> {t("store.unreadable", { n: summary.unreadable })}</span>}
          </p>
          <div role="tablist" className="flex flex-wrap gap-1 border-b border-border">
            {tabs.map((id) => (
              <button key={id} type="button" role="tab" aria-selected={tab === id} onClick={() => { setTab(id); setChosen(new Map()); }}
                className={cn("border-b-2 px-3 py-1.5", tab === id ? "border-accent font-semibold text-accent" : "border-transparent")}>
                {t(`store.${id}`)}
              </button>
            ))}
          </div>

          {picked.length > 0 && (
            <div className="sticky -top-6 z-10 bg-bg py-2">
              <Button variant="primary" disabled={busy !== null} onClick={() => setConfirming(true)}>
                {t("store.recycle", { n: picked.length, size: bytes(pickedBytes) })}
              </Button>
            </div>
          )}

          {tab === "explore" && contents && (
            <Card>
              <nav className="mb-2 flex flex-wrap items-center gap-1">
                {contents.trail.map(([id, label], index) => (
                  <span key={id}>
                    {index > 0 && <span className="text-muted">› </span>}
                    <button type="button" className="hover:underline" onClick={() => open(summary.id, id)}>{label}</button>
                  </span>
                ))}
              </nav>
              {map.length > 0 && (
                <div className="mb-3 h-56">
                  <ResponsiveContainer>
                    <Treemap data={map} dataKey="size" nameKey="name" stroke="var(--surface)" fill="var(--accent)" isAnimationActive={false}
                      onClick={(node) => { const id = (node as unknown as { id?: number }).id; if (id !== undefined) open(summary.id, id); }}>
                      <Tooltip formatter={(value) => bytes(Number(value))} />
                    </Treemap>
                  </ResponsiveContainer>
                </div>
              )}
              {contents.folders.map((f) => line(f, true, { pick: false, exclude: true }))}
              {contents.files.map((f) => line(f, false))}
            </Card>
          )}

          {tab === "large" && (
            <Card>
              <select value={category} onChange={(e) => { setCategory(e.target.value as Category | ""); setChosen(new Map()); }} className={cn(control, "mb-2")} aria-label={t("store.byType")}>
                <option value="">{t("store.all")}</option>
                {categories.map((c) => <option key={c} value={c}>{t(`store.${c}`)}</option>)}
              </select>
              {list(rows, false)}
            </Card>
          )}

          {tab === "old" && (
            <Card>
              <p className="mb-2 text-muted">{t("store.oldHint")}</p>
              {list(rows, false, (e) => new Date(e.modified * 1000).toLocaleDateString(locale))}
            </Card>
          )}

          {tab === "duplicates" && (
            <div className="flex flex-col gap-2">
              <p className="text-muted">{t("store.duplicatesHint")}</p>
              <div><Button onClick={findDuplicates} disabled={busy !== null}>{t("store.find")}</Button></div>
              {groups?.length === 0 && <p className="text-muted">{t("store.nothing")}</p>}
              {groups?.map((group) => (
                <Card key={group.files[0].id}>
                  <h3 className="mb-1 font-semibold">{t("store.wasted", { n: group.files.length, size: bytes(group.size) })}</h3>
                  {group.files.map((file) => line(file, false))}
                </Card>
              ))}
            </div>
          )}

          {tab === "empty" && (
            <div className="flex flex-col gap-2">
              <p className="text-muted">{t("store.emptyHint")}</p>
              <Card><h3 className="mb-1 font-semibold">{t("store.emptyFolders")}</h3>{list(emptyFolders, true)}</Card>
              <Card><h3 className="mb-1 font-semibold">{t("store.emptyFiles")}</h3>{list(rows, false)}</Card>
            </div>
          )}

          {tab === "types" && (
            <div className="flex flex-col gap-2">
              <Card><h3 className="mb-1 font-semibold">{t("store.byType")}</h3>{bars(summary.categories, (key) => t(`store.${key as Category}`))}</Card>
              <Card><h3 className="mb-1 font-semibold">{t("store.byExtension")}</h3>{bars(summary.extensions, (key) => (key ? `.${key}` : t("store.noExtension")))}</Card>
              <Card>
                <h3 className="font-semibold">{t("store.apps")}</h3>
                <p className="mb-2 text-muted">{t("store.appsHint")}</p>
                {summary.applications.length ? summary.applications.map((e) => line(e, true, { pick: false })) : <p className="text-muted">{t("store.nothing")}</p>}
              </Card>
            </div>
          )}

          {tab === "projects" && (
            <Card>
              <p className="mb-2 text-muted">{t("store.projectsHint")}</p>
              {summary.dependencies.length
                ? summary.dependencies.map((d) => line(d, true, { pick: false, detail: d.idleDays === null ? d.kind : `${d.kind} · ${t("store.idle", { days: d.idleDays })}` }))
                : <p className="text-muted">{t("store.nothing")}</p>}
            </Card>
          )}
        </>
      )}

      {excluded.length > 0 && (
        <Card>
          <h3 className="mb-1 font-semibold">{t("store.excluded")}</h3>
          {excluded.map((path) => (
            <div key={path} className="flex items-center gap-2 border-t border-border py-1.5">
              <span className="min-w-0 flex-1 break-all">{path}</span>
              <Button variant="link" onClick={() => api.removeExclusion(path).then(api.exclusions).then(setExcluded).catch(fail)}>{t("store.include")}</Button>
            </div>
          ))}
        </Card>
      )}

      <Dialog open={confirming} onClose={() => setConfirming(false)} title={t("store.recycleTitle", { n: picked.length })}>
        <p>{t("store.recycleBody")}</p>
        <div className="min-h-0 overflow-auto text-xs">{picked.map((c) => <div key={c.entry.path} className="break-all py-0.5">{c.entry.path}</div>)}</div>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setConfirming(false)}>{t("clean.cancel")}</Button>
          <Button variant="primary" onClick={recycle}>{t("store.recycle", { n: picked.length, size: bytes(pickedBytes) })}</Button>
        </div>
      </Dialog>
    </div>
  );
}
