// What the user ticked, and what that adds up to.
import type { RuleResult, ScanResult, Selection } from "./api";

export type Excluded = Record<string, Record<number, number>>; // rule id -> file index -> size

export interface Choice { rules: Set<string>; drives: Set<string>; excluded: Excluded }

export const canClean = (rule: RuleResult) => !rule.needsAdmin && !rule.blockedBy && rule.files > 0;

export function defaultChoice(scan: ScanResult): Choice {
  return {
    rules: new Set(scan.rules.filter((r) => canClean(r) && r.selectedByDefault).map((r) => r.id)),
    drives: new Set(), // the Recycle Bin is never preselected
    excluded: {},
  };
}

export function totals(scan: ScanResult, choice: Choice) {
  let items = 0;
  let bytes = 0;
  for (const rule of scan.rules) {
    if (!choice.rules.has(rule.id) || !canClean(rule)) continue;
    const excluded = Object.values(choice.excluded[rule.id] ?? {});
    items += rule.files - excluded.length;
    bytes += rule.bytes - excluded.reduce((sum, value) => sum + value, 0);
  }
  for (const bin of scan.bins) {
    if (!choice.drives.has(bin.drive)) continue;
    items += bin.items;
    bytes += bin.bytes;
  }
  return { items, bytes };
}

export function toRequest(scan: ScanResult, choice: Choice): { selection: Selection[]; drives: string[] } {
  return {
    selection: scan.rules
      .filter((r) => choice.rules.has(r.id) && canClean(r))
      .map((r) => ({ ruleId: r.id, excluded: Object.keys(choice.excluded[r.id] ?? {}).map(Number) })),
    drives: [...choice.drives],
  };
}
