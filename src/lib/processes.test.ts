import { describe, expect, it } from "vitest";
import type { ProcessRow } from "./api";
import { lines, type Sort } from "./processes";

const row = (pid: number, name: string, extra: Partial<ProcessRow> = {}): ProcessRow => ({
  pid, parent: null, created: String(pid), name, path: `C:\\${name}`, company: null, cpu: 0, memory: pid,
  read: 0, write: 0, gpu: null, gpuMemory: 0, connections: 0, kind: "user", protected: false, heavy: false, ...extra,
});

const rows = [
  row(1, "shell.exe", { kind: "system" }),
  row(2, "app.exe", { parent: 1, cpu: 5, memory: 100 }),
  row(3, "app.exe", { parent: 2, cpu: 9, memory: 200 }),
];
const byCpu: Sort = { key: "cpu", descending: true };
const names = (result: ReturnType<typeof lines>) => result.map((l) => `${"-".repeat(l.depth)}${l.row.pid}`);

describe("process lines", () => {
  it("sorts and filters a flat list", () => {
    expect(names(lines(rows, "list", "user", "", byCpu, new Set()))).toEqual(["3", "2"]);
    expect(names(lines(rows, "list", "all", "shell", byCpu, new Set()))).toEqual(["1"]);
  });

  it("keeps the ancestors of a match in the tree and can collapse a branch", () => {
    expect(names(lines(rows, "tree", "all", "3", byCpu, new Set()))).toEqual(["1", "-2", "--3"]);
    expect(names(lines(rows, "tree", "all", "", byCpu, new Set(["2:2"])))).toEqual(["1", "-2"]);
  });

  it("adds up an application group and opens it on demand", () => {
    const closed = lines(rows, "grouped", "all", "", byCpu, new Set());
    expect(closed.map((l) => [l.row.name, l.group, l.row.cpu, l.row.memory])).toEqual([
      ["app.exe", 2, 14, 300],
      ["shell.exe", undefined, 0, 1],
    ]);
    expect(lines(rows, "grouped", "all", "", byCpu, new Set([closed[0].key]))).toHaveLength(4);
  });
});
