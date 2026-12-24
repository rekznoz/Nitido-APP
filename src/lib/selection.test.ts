import { describe, expect, it } from "vitest";
import type { RuleResult, ScanResult } from "./api";
import { tables, translate } from "./i18n";
import { defaultChoice, toRequest, totals } from "./selection";

const rule = (id: string, extra: Partial<RuleResult> = {}): RuleResult => ({
  id, category: "system", name: { es: id, en: id }, info: { es: "", en: "" }, source: "", risk: "low",
  selectedByDefault: true, needsAdmin: false, blockedBy: null, folders: [], files: 2, bytes: 100, ...extra,
});

const scan: ScanResult = {
  id: 1,
  rules: [rule("a"), rule("optional", { selectedByDefault: false }), rule("blocked", { blockedBy: "x.exe" })],
  bins: [{ drive: "C:\\", bytes: 50, items: 1 }],
};

describe("selection", () => {
  it("never preselects the Recycle Bin, optional or blocked rules", () => {
    const choice = defaultChoice(scan);
    expect([...choice.rules]).toEqual(["a"]);
    expect(choice.drives.size).toBe(0);
  });

  it("subtracts excluded files and sends their indices", () => {
    const choice = defaultChoice(scan);
    choice.excluded = { a: { 1: 30 } };
    expect(totals(scan, choice)).toEqual({ items: 1, bytes: 70 });
    expect(toRequest(scan, choice)).toEqual({ selection: [{ ruleId: "a", excluded: [1] }], drives: [] });
  });
});

describe("translations", () => {
  it("keeps the same placeholders in both languages", () => {
    const placeholders = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();
    for (const key of Object.keys(tables.es) as (keyof typeof tables.es)[]) {
      expect(placeholders(tables.en[key]), key).toEqual(placeholders(tables.es[key]));
    }
    expect(translate("en", "clean.selected", { size: "1 MB" })).toBe("Selected: 1 MB");
  });
});
