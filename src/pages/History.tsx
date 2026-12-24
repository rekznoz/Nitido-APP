import { useCallback, useEffect, useState } from "react";
import { Button, Card } from "../components/ui";
import { api, type Operation } from "../lib/api";
import { size } from "../lib/format";
import { useStore, useT } from "../lib/store";

export default function History() {
  const t = useT();
  const language = useStore((s) => s.settings.language);
  const fail = useStore((s) => s.fail);
  const [operations, setOperations] = useState<Operation[]>();
  const [message, setMessage] = useState("");

  const refresh = useCallback(() => api.history().then(setOperations).catch(fail), [fail]);
  useEffect(() => { refresh(); }, [refresh]);

  const title = (op: Operation) =>
    t(op.kind === "startup" ? (op.detail === "enabled" ? "history.enabled" : "history.disabled") : `history.${op.kind}`,
      { target: op.kind === "privacy" || op.kind === "service" || op.kind === "power" ? op.detail : op.kind === "maintenance" ? `${op.target} ${op.detail}` : op.target });

  if (!operations) return <p className="text-muted">{t("loading")}</p>;
  if (!operations.length) return <p>{t("history.empty")}</p>;

  return (
    <div className="flex flex-col gap-2">
      {message && <div role="status" className="rounded-md border border-accent/50 bg-accent/10 p-3">{message}</div>}
      {operations.map((op) => (
        <Card key={op.id} className="flex items-center gap-3">
          <div className="min-w-0 flex-1">
            <div className="font-semibold">{title(op)}{op.bytes > 0 && ` · ${size(op.bytes, language)}`}</div>
            <div className="text-muted">{new Date(op.time * 1000).toLocaleString(language)}</div>
          </div>
          {op.kind === "uninstall" && op.detail ? (
            <Button onClick={() => api.reinstallApp(op.id)
              .then((how) => setMessage(t(how === "store" ? "history.openedStore" : "history.registered"))).catch(fail)}>
              {t("history.reinstall")}
            </Button>
          ) : op.reverted ? <span className="text-muted">{t("history.reverted")}</span>
            : op.reversible ? <Button onClick={() => api.revert(op.id).then(refresh).catch(fail)}>{t("history.revert")}</Button>
              : <span className="text-muted">{t(op.kind === "recycle" ? "history.inBin" : "history.irreversible")}</span>}
        </Card>
      ))}
    </div>
  );
}
