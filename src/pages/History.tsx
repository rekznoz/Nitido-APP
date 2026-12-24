import { AppWindow, Cog, History as HistoryIcon, Keyboard, Power, ShieldCheck, Trash2, Undo2, Wrench, Zap, type LucideIcon } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Alert, Badge, Button, Card, Empty, IconChip, Loading } from "../components/ui";
import { api, type Operation } from "../lib/api";
import { size } from "../lib/format";
import { useStore, useT } from "../lib/store";

const icons: Record<string, LucideIcon> = { startup: Power, clean: Trash2, recycle: Trash2, uninstall: AppWindow, privacy: ShieldCheck, service: Cog, power: Zap, maintenance: Wrench, keymap: Keyboard };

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

  if (!operations) return <Loading label={t("loading")} />;
  if (!operations.length) return <Card><Empty icon={HistoryIcon}>{t("history.empty")}</Empty></Card>;

  return (
    <div className="flex flex-col gap-2">
      {message && <Alert tone="good">{message}</Alert>}
      {operations.map((op) => (
        <Card key={op.id} className="flex items-center gap-3 !p-4">
          <IconChip icon={icons[op.kind] ?? HistoryIcon} tone={op.reverted ? "neutral" : "accent"} />
          <div className="min-w-0 flex-1">
            <div className="font-semibold">{title(op)}{op.bytes > 0 && ` · ${size(op.bytes, language)}`}</div>
            <div className="text-muted">{new Date(op.time * 1000).toLocaleString(language)}</div>
          </div>
          {op.kind === "uninstall" && op.detail ? (
            <Button onClick={() => api.reinstallApp(op.id)
              .then((how) => setMessage(t(how === "store" ? "history.openedStore" : "history.registered"))).catch(fail)}>
              {t("history.reinstall")}
            </Button>
          ) : op.reverted ? <Badge tone="good">{t("history.reverted")}</Badge>
            : op.reversible ? <Button onClick={() => api.revert(op.id).then(refresh).catch(fail)}><Undo2 size={14} />{t("history.revert")}</Button>
              : <Badge tone={op.kind === "recycle" ? "info" : "neutral"}>{t(op.kind === "recycle" ? "history.inBin" : "history.irreversible")}</Badge>}
        </Card>
      ))}
    </div>
  );
}
