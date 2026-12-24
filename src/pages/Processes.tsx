import { ChevronDown, ChevronRight, Shield, TriangleAlert } from "lucide-react";
import { useMemo, useState, type ReactNode } from "react";
import { Alert, Button, Card, Checkbox, cn, Dialog, Loading } from "../components/ui";
import { api, type Priority, type ProcessDetails, type ProcessRow } from "../lib/api";
import { number, size } from "../lib/format";
import { keyOf, lines, type Filter, type Sort, type SortKey, type View } from "../lib/processes";
import { useStore, useT } from "../lib/store";
import { usePoll } from "../lib/usePoll";

const ROW = 30; // pixels; only the rows in view are rendered
const COLUMNS = "grid grid-cols-[minmax(200px,1fr)_60px_84px_88px_52px_56px] xl:grid-cols-[minmax(240px,1fr)_60px_84px_88px_52px_56px_170px] gap-2 px-3 items-center";
const priorities: Priority[] = ["idle", "belowNormal", "normal", "aboveNormal", "high"];
const headers: [SortKey, string][] = [["name", ""], ["cpu", "text-right"], ["memory", "text-right"], ["io", "text-right"],
  ["gpu", "text-right"], ["net", "text-right"], ["company", "hidden xl:block"]];

function Select<T extends string>({ label, value, options, onChange }:
  { label: string; value: T; options: [T, string][]; onChange: (value: T) => void }) {
  return (
    <label className="flex items-center gap-2">{label}
      <select value={value} onChange={(e) => onChange(e.target.value as T)} className="field">
        {options.map(([id, text]) => <option key={id} value={id}>{text}</option>)}
      </select>
    </label>
  );
}

/** A tint that deepens with use; the number stays the source of truth. */
const heat = (share: number, color: string) => ({ background: `color-mix(in srgb, ${color} ${Math.round(Math.min(1, share) * 40)}%, transparent)` });

export default function Processes() {
  const t = useT();
  const locale = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [rows, setRows] = useState<ProcessRow[]>();
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [view, setView] = useState<View>("list");
  const [sort, setSort] = useState<Sort>({ key: "cpu", descending: true });
  const [toggled, setToggled] = useState(new Set<string>());
  const [selected, setSelected] = useState<string>();
  const [scroll, setScroll] = useState(0);
  const [message, setMessage] = useState("");
  const [ending, setEnding] = useState<{ row: ProcessRow; tree: boolean }>();
  const [properties, setProperties] = useState<{ row: ProcessRow; details: ProcessDetails }>();
  const [priority, setPriority] = useState<Priority>("normal");
  const [affinity, setAffinity] = useState(0n);

  usePoll(api.processes, setRows);

  const shown = useMemo(() => lines(rows ?? [], view, filter, search, sort, toggled), [rows, view, filter, search, sort, toggled]);
  const current = rows?.find((r) => keyOf(r) === selected);

  if (!rows) return <Loading label={t("loading")} />;

  const first = Math.max(0, Math.min(Math.floor(scroll / ROW) - 5, shown.length - 1));
  const window_ = shown.slice(first, first + 40);

  function toggle(key: string) {
    setToggled((old) => {
      const next = new Set(old);
      if (!next.delete(key)) next.add(key);
      return next;
    });
  }

  async function end() {
    if (!ending) return;
    const { row, tree } = ending;
    setEnding(undefined);
    setMessage("");
    try {
      const result = await api.endProcess(row.pid, row.created, tree);
      setMessage(t("proc.ended", { n: result.ended, refused: result.refused }));
    } catch (error) {
      fail(error);
    }
  }

  async function showProperties(row: ProcessRow) {
    try {
      const details = await api.processDetails(row.pid, row.created);
      setPriority(details.priority ?? "normal");
      setAffinity(BigInt(details.affinity ?? "0"));
      setMessage("");
      setProperties({ row, details });
    } catch (error) {
      fail(error);
    }
  }

  async function apply() {
    if (!properties) return;
    const { row, details } = properties;
    // Only what the user changed is sent.
    const newPriority = priority !== details.priority ? priority : null;
    const newAffinity = details.affinity !== null && affinity.toString() !== details.affinity ? affinity.toString() : null;
    setProperties(undefined);
    if (newPriority === null && newAffinity === null) return;
    try {
      await api.tuneProcess(row.pid, row.created, newPriority, newAffinity);
      setMessage(t("proc.applied"));
    } catch (error) {
      fail(error);
    }
  }

  const fact = (name: string, content: ReactNode) => (
    <div><dt className="text-muted">{name}</dt><dd className="break-all">{content || t("home.unavailable")}</dd></div>
  );
  const percent = (value: number | null) => (value === null ? "—" : `${number(value, locale)} %`);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-3">
        <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("proc.search")} aria-label={t("proc.search")}
          className="field min-w-56 flex-1" />
        <Select label={t("proc.filter")} value={filter} onChange={setFilter}
          options={(["all", "user", "system", "critical", "heavy"] as const).map((id) => [id, t(`proc.${id}`)])} />
        <Select label={t("proc.view")} value={view} onChange={(next) => { setView(next); setToggled(new Set()); }}
          options={(["list", "tree", "grouped"] as const).map((id) => [id, t(`proc.${id}`)])} />
      </div>

      {message && <Alert tone="good">{message}</Alert>}

      <div className="flex min-h-9 flex-wrap items-center gap-2">
        {current ? (
          <>
            <strong className="mr-2">{current.name} ({current.pid})</strong>
            <Button disabled={current.protected} onClick={() => setEnding({ row: current, tree: false })}>{t("proc.end")}</Button>
            <Button disabled={current.protected} onClick={() => setEnding({ row: current, tree: true })}>{t("proc.endTree")}</Button>
            <Button disabled={!current.path} onClick={() => api.openProcessLocation(current.pid, current.created).catch(fail)}>{t("proc.open")}</Button>
            <Button disabled={current.created === "0"} onClick={() => showProperties(current)}>{t("proc.properties")}</Button>
            {current.protected && <span className="text-muted">{t("proc.protected")}</span>}
          </>
        ) : <span className="text-muted">{t("proc.select")}</span>}
        <span className="ml-auto text-muted">{t("proc.count", { n: rows.length })}</span>
      </div>

      <Card className="!p-0">
        <div className={cn(COLUMNS, "border-b border-border py-2 font-semibold")}>
          {headers.map(([key, align]) => (
            <button key={key} type="button" className={cn("truncate text-left", align)}
              onClick={() => setSort({ key, descending: sort.key === key ? !sort.descending : key !== "name" && key !== "company" })}>
              {t(`proc.${key}`)}{sort.key === key && (sort.descending ? " ↓" : " ↑")}
            </button>
          ))}
        </div>
        <div className="h-[55vh] overflow-auto" onScroll={(e) => setScroll(e.currentTarget.scrollTop)}>
          <div className="relative" style={{ height: shown.length * ROW }}>
            <div className="absolute inset-x-0" style={{ top: first * ROW }}>
              {window_.map((line) => {
                const { row } = line;
                const isGroup = line.group !== undefined;
                const expandable = isGroup || (view === "tree" && line.children > 0);
                const open = isGroup ? toggled.has(line.key) : !toggled.has(line.key);
                // Windows hides the figures of some protected processes: show that, not a zero.
                const known = row.memory > 0;
                return (
                  <div key={line.key} style={{ height: ROW }} aria-selected={!isGroup && line.key === selected}
                    onClick={() => (isGroup ? toggle(line.key) : setSelected(line.key))}
                    className={cn(COLUMNS, "cursor-pointer tabular-nums hover:bg-bg", !isGroup && line.key === selected && "!bg-accent/20")}>
                    <div className="flex min-w-0 items-center gap-1" style={{ paddingLeft: line.depth * 16 }}>
                      {expandable ? (
                        <button type="button" aria-label={row.name} aria-expanded={open}
                          onClick={(e) => { e.stopPropagation(); toggle(line.key); }}>
                          {open ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                        </button>
                      ) : <span className="w-3.5 shrink-0" />}
                      <button type="button" className="truncate text-left" title={row.path ?? row.name}
                        onClick={(e) => { e.stopPropagation(); if (isGroup) toggle(line.key); else setSelected(line.key); }}>
                        {row.name} <span className="text-muted">{isGroup ? `× ${line.group}` : row.pid}</span>
                      </button>
                      {row.kind === "critical" && !isGroup && <Shield size={13} className="shrink-0 text-muted" aria-label={t("proc.critical")} />}
                      {row.heavy && <span title={t("proc.heavyHint")}><TriangleAlert size={13} className="shrink-0 text-amber-500" aria-label={t("proc.heavy")} /></span>}
                    </div>
                    <span className="rounded px-1 text-right" style={heat(known ? row.cpu / 50 : 0, "var(--s1)")}>{known ? percent(row.cpu) : "—"}</span>
                    <span className="rounded px-1 text-right" style={heat(known ? row.memory / 2e9 : 0, "var(--s7)")}>{known ? size(row.memory, locale) : "—"}</span>
                    <span className="text-right">{known ? `${size(row.read + row.write, locale)}/s` : "—"}</span>
                    <span className="text-right">{percent(row.gpu)}</span>
                    <span className="text-right">{row.connections || "—"}</span>
                    <span className="hidden truncate text-muted xl:block">{row.company}</span>
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      </Card>
      <p className="text-xs text-muted">{t("proc.note")}</p>

      <Dialog open={!!ending} onClose={() => setEnding(undefined)} title={t("proc.confirmTitle", { name: ending?.row.name ?? "" })}>
        <p>{ending && t(ending.tree ? "proc.confirmTree" : "proc.confirm", { pid: ending.row.pid })}</p>
        <div className="flex justify-end gap-2">
          <Button onClick={() => setEnding(undefined)}>{t("clean.cancel")}</Button>
          <Button variant="primary" onClick={end}>{t(ending?.tree ? "proc.endTree" : "proc.end")}</Button>
        </div>
      </Dialog>

      <Dialog open={!!properties} onClose={() => setProperties(undefined)} title={properties?.row.name ?? ""}>
        {properties && (
          <div className="flex min-h-0 flex-col gap-4 overflow-auto">
            <dl className="flex flex-col gap-2">
              {fact(t("proc.description"), properties.details.description)}
              {fact(t("proc.company"), properties.details.company)}
              {fact(t("proc.version"), properties.details.version)}
              {fact(t("proc.path"), properties.details.path)}
              {fact(t("proc.command"), properties.details.command)}
              {fact(t("proc.signature"), [
                t(`proc.${properties.details.signature.status}`),
                properties.details.signature.signer,
                properties.details.signature.catalog ? t("proc.catalog") : "",
              ].filter(Boolean).join(" · "))}
              {properties.row.gpuMemory > 0 &&
                fact(t("perf.gpuMemory"), size(properties.row.gpuMemory, locale))}
            </dl>
            {!properties.row.protected && properties.details.priority && (
              <Select label={t("proc.priority")} value={priority} onChange={setPriority}
                options={priorities.map((id) => [id, t(`proc.${id}`)])} />
            )}
            {!properties.row.protected && properties.details.affinity && (
              <div>
                <div className="mb-1">{t("proc.affinity")}</div>
                <div className="flex flex-wrap gap-3">
                  {Array.from({ length: Math.min(properties.details.processors, 64) }, (_, index) => {
                    const bit = 1n << BigInt(index);
                    return (
                      <label key={index} className="flex items-center gap-1">
                        <Checkbox label={`CPU ${index}`} checked={(affinity & bit) !== 0n}
                          // At least one processor must stay allowed.
                          onChange={(on) => setAffinity(on ? affinity | bit : (affinity & ~bit) || affinity)} />
                        {index}
                      </label>
                    );
                  })}
                </div>
              </div>
            )}
          </div>
        )}
        <div className="flex justify-end gap-2">
          <Button onClick={() => setProperties(undefined)}>{t("clean.close")}</Button>
          {properties && !properties.row.protected && <Button variant="primary" onClick={apply}>{t("proc.apply")}</Button>}
        </div>
      </Dialog>
    </div>
  );
}
