import { describe, expect, it } from "vitest";
import { advise, type Readings } from "./analysis";
import { tables } from "./i18n";

const GB = 1024 ** 3;
const metrics = (free: number) => ({ memoryUsed: 1, memoryTotal: 10, processes: [], disks: [{ mount: "C:\\", total: 100 * GB, free }] });
const readings = (value: unknown) => value as Readings;

describe("smart analysis", () => {
  it("recommends nothing when there is nothing to justify it", () => {
    expect(advise({}, "es")).toEqual([]);
    expect(advise(readings({ metrics: metrics(50 * GB), disks: [{ verdict: "good", letters: [] }] }), "es")).toEqual([]);
  });

  it("puts data at risk first and has a text for every title and reason", () => {
    const found = advise(readings({
      metrics: metrics(2 * GB),
      disks: [{ verdict: "risk", letters: ["F:"], name: "WDC" }],
      startup: [{ enabled: true, missing: false, class: "optional", toggleable: true, protected: false, name: "A" }],
      privacy: [{ category: "ads", compatible: true, private: false, name: { es: "Anuncios", en: "Ads" } }],
      updates: [{ ok: true, time: "2026-01-01", message: "" }, { ok: false, time: "2026-02-01", message: "KB1" }],
    }), "es");
    expect(found.map((a) => a.id)).toEqual(["disk-0", "full-C:\\", "update", "startup", "ads"]);
    expect(found[0]).toMatchObject({ level: "important", page: "maintenance", tab: "disks" });
    for (const a of found) for (const table of Object.values(tables)) {
      expect(table[a.title]).toBeTruthy();
      expect(table[a.reason]).toBeTruthy();
    }
  });

  it("suggests nothing as dispensable on a server", () => {
    const found = advise(readings({
      system: { server: true, build: 20348 },
      startup: [{ enabled: true, missing: false, class: "optional", toggleable: true, protected: false, name: "A" }],
      apps: [{ removable: true, broken: false, name: "B", advice: { level: "conservative" } }],
    }), "es");
    expect(found).toEqual([]);
  });

  it("counts only the cleaning that would be preselected", () => {
    const rule = { selectedByDefault: true, needsAdmin: false, blockedBy: null, files: 1, bytes: GB };
    const found = advise(readings({ cleanup: { rules: [rule, { ...rule, selectedByDefault: false }], bins: [] } }), "en");
    expect(found).toHaveLength(1);
    expect(found[0].values.size).toContain("1");
  });
});
