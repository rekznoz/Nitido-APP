import { useEffect, useState } from "react";
import { api, type Change, type ChangeOutcome, type PowerScheme, type PrivacyItem, type Service } from "../lib/api";
import { useStore, useT } from "../lib/store";
import { Button, Dialog } from "./ui";

export const startName = (start: number) => start === 2 ? "svc.auto" : start === 3 ? "svc.manual" : start === 4 ? "svc.disabled" : "svc.system";

/** Readable text for a change, from the lists the backend produced. */
export function useDescribe(privacy: PrivacyItem[], services: Service[], schemes: PowerScheme[]) {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  return (change: Change): { title: string; detail: string; admin: boolean } => {
    if ("privacy" in change) {
      const item = privacy.find((p) => p.id === change.privacy.id);
      const state = (apply: boolean) => (apply ? item?.applied : item?.normal)?.[language] ?? "";
      return {
        title: `${item?.name[language] ?? change.privacy.id}: ${state(!change.privacy.private)} → ${state(change.privacy.private)}`,
        detail: change.privacy.private ? item?.effect[language] ?? "" : t("privacy.restoreDefault"),
        admin: item?.needsAdmin ?? false,
      };
    }
    if ("service" in change) {
      const service = services.find((s) => s.name === change.service.name);
      return {
        title: `${service?.display ?? change.service.name}: ${t(startName(change.service.start))}`,
        detail: service?.rule?.effect[language] ?? "",
        admin: true,
      };
    }
    return { title: `${t("profiles.power")}: ${schemes.find((s) => s.id === change.power.scheme)?.name ?? change.power.scheme}`, detail: "", admin: false };
  };
}

/** Preview of a list of changes, applied only after confirming. `changes` null keeps it closed. */
export function ApplyDialog({ changes, describe, onClose, onDone }: {
  changes: Change[] | null;
  describe: ReturnType<typeof useDescribe>;
  onClose: () => void;
  onDone: () => void;
}) {
  const t = useT();
  const fail = useStore((s) => s.fail);
  const [busy, setBusy] = useState(false);
  const [outcomes, setOutcomes] = useState<ChangeOutcome[]>();
  useEffect(() => { setOutcomes(undefined); }, [changes]);

  async function apply() {
    setBusy(true);
    try {
      setOutcomes(await api.applyChanges(changes!));
      onDone();
    } catch (error) {
      fail(error);
    }
    setBusy(false);
  }

  return (
    <Dialog open={changes !== null} onClose={() => !busy && onClose()} title={t(outcomes ? "changes.result" : "changes.preview")}>
      <div className="min-h-0 overflow-auto">
        {(outcomes?.map((o) => ({ change: o.change, outcome: o })) ?? changes?.map((change) => ({ change, outcome: undefined })) ?? []).map(({ change, outcome }, index) => {
          const { title, detail, admin } = describe(change);
          return (
            <div key={index} className="border-t border-border py-1.5">
              <div className="font-semibold">{title}</div>
              {outcome ? (
                <div className={outcome.ok ? "text-muted" : "text-amber-500"}>
                  {outcome.ok ? t("changes.done") : outcome.error === "cancelled" ? t("changes.cancelled") : outcome.error}
                </div>
              ) : (
                <div className="text-muted">{[detail, admin && t("startup.admin")].filter(Boolean).join(" · ")}</div>
              )}
            </div>
          );
        })}
      </div>
      <p className="text-muted">{t(outcomes ? "changes.after" : "changes.reversible")}</p>
      <div className="flex justify-end gap-2">
        {outcomes ? <Button variant="primary" onClick={onClose}>{t("changes.close")}</Button> : (
          <>
            <Button disabled={busy} onClick={onClose}>{t("clean.cancel")}</Button>
            <Button variant="primary" disabled={busy || !changes?.length} onClick={apply}>{t(busy ? "changes.applying" : "changes.apply")}</Button>
          </>
        )}
      </div>
    </Dialog>
  );
}
