// Turns the process list into the lines on screen: filtered, sorted, as a list, tree or groups.
import type { ProcessRow } from "./api";

export type Filter = "all" | "user" | "system" | "critical" | "heavy";
export type View = "list" | "tree" | "grouped";
export type SortKey = "name" | "cpu" | "memory" | "io" | "gpu" | "net" | "company";
export interface Sort { key: SortKey; descending: boolean }

export interface Line {
  key: string;
  row: ProcessRow;
  depth: number;
  children: number;
  /** Set on the header line of an application group; `row` then holds its totals. */
  group?: number;
}

export const keyOf = (row: ProcessRow) => `${row.pid}:${row.created}`;

const value: Record<SortKey, (row: ProcessRow) => number | string> = {
  name: (r) => r.name.toLowerCase(),
  company: (r) => (r.company ?? "").toLowerCase(),
  cpu: (r) => r.cpu,
  memory: (r) => r.memory,
  io: (r) => r.read + r.write,
  gpu: (r) => r.gpu ?? 0,
  net: (r) => r.connections,
};

export function compare(sort: Sort) {
  return (a: ProcessRow, b: ProcessRow) => {
    const x = value[sort.key](a);
    const y = value[sort.key](b);
    const order = x < y ? -1 : x > y ? 1 : a.pid - b.pid;
    return sort.descending ? -order : order;
  };
}

export function matches(row: ProcessRow, filter: Filter, search: string) {
  if (filter === "heavy" ? !row.heavy : filter !== "all" && row.kind !== filter) return false;
  const needle = search.trim().toLowerCase();
  return !needle || `${row.name} ${row.pid} ${row.company ?? ""}`.toLowerCase().includes(needle);
}

/** `toggled` holds the lines whose default (tree: open, group: closed) was flipped. */
export function lines(rows: ProcessRow[], view: View, filter: Filter, search: string, sort: Sort, toggled: Set<string>): Line[] {
  const order = compare(sort);
  const wanted = rows.filter((r) => matches(r, filter, search));
  const line = (row: ProcessRow, depth = 0, children = 0): Line => ({ key: keyOf(row), row, depth, children });

  if (view === "list") return wanted.sort(order).map((r) => line(r));

  if (view === "grouped") {
    const groups = new Map<string, ProcessRow[]>();
    for (const row of wanted) {
      const id = (row.path ?? row.name).toLowerCase();
      groups.set(id, [...(groups.get(id) ?? []), row]);
    }
    const headers = [...groups].map(([id, members]) => {
      const sum = (pick: (r: ProcessRow) => number) => members.reduce((total, r) => total + pick(r), 0);
      const total: ProcessRow = {
        ...members[0],
        cpu: sum((r) => r.cpu), memory: sum((r) => r.memory), read: sum((r) => r.read), write: sum((r) => r.write),
        gpu: members.some((r) => r.gpu !== null) ? sum((r) => r.gpu ?? 0) : null,
        connections: sum((r) => r.connections), heavy: members.some((r) => r.heavy),
      };
      return { id, total, members };
    });
    headers.sort((a, b) => order(a.total, b.total));
    return headers.flatMap(({ id, total, members }) => {
      if (members.length === 1) return [line(members[0])];
      const header: Line = { key: `group ${id}`, row: total, depth: 0, children: members.length, group: members.length };
      return toggled.has(header.key) ? [header, ...members.sort(order).map((r) => line(r, 1))] : [header];
    });
  }

  // Tree: matching processes plus their ancestors, so each one keeps its place.
  const byPid = new Map(rows.map((r) => [r.pid, r]));
  const visible = new Set<number>();
  for (const row of wanted) {
    for (let next: ProcessRow | undefined = row; next && !visible.has(next.pid);
      next = next.parent === null ? undefined : byPid.get(next.parent)) visible.add(next.pid);
  }
  const childrenOf = new Map<number | null, ProcessRow[]>();
  for (const row of rows) {
    if (!visible.has(row.pid)) continue;
    const parent = row.parent !== null && visible.has(row.parent) ? row.parent : null;
    childrenOf.set(parent, [...(childrenOf.get(parent) ?? []), row]);
  }
  const result: Line[] = [];
  const seen = new Set<number>();
  const walk = (parent: number | null, depth: number) => {
    for (const row of (childrenOf.get(parent) ?? []).sort(order)) {
      if (seen.has(row.pid)) continue;
      seen.add(row.pid);
      const entry = line(row, depth, childrenOf.get(row.pid)?.length ?? 0);
      result.push(entry);
      if (!toggled.has(entry.key)) walk(row.pid, depth + 1);
    }
  };
  walk(null, 0);
  return result;
}
