// Small components following the shadcn/ui pattern: Radix primitives styled with Tailwind.
import { Check, CircleAlert, CircleCheck, Info, LoaderCircle, OctagonAlert, type LucideIcon } from "lucide-react";
import { Checkbox as CheckboxPrimitive, Dialog as DialogPrimitive, Switch as SwitchPrimitive } from "radix-ui";
import type { ButtonHTMLAttributes, ReactNode } from "react";
import { useT } from "../lib/store";

export const cn = (...classes: (string | false | null | undefined)[]) => classes.filter(Boolean).join(" ");

export type Tone = "neutral" | "accent" | "good" | "warn" | "bad" | "info";
const soft: Record<Tone, string> = {
  neutral: "bg-muted/12 text-muted",
  accent: "bg-accent/12 text-accent",
  good: "bg-good/12 text-good",
  warn: "bg-warn/14 text-warn",
  bad: "bg-bad/12 text-bad",
  info: "bg-info/12 text-info",
};
const toneIcon: Record<Tone, LucideIcon> = {
  neutral: Info, accent: Info, info: Info, good: CircleCheck, warn: CircleAlert, bad: OctagonAlert,
};

const variants = {
  primary: "bg-accent text-accent-fg shadow-sm hover:brightness-110",
  outline: "border border-border bg-surface hover:border-accent/60 hover:bg-surface-2",
  link: "text-accent underline-offset-4 hover:underline !px-0 !py-0",
};

export function Button({ variant = "outline", className, ...props }:
  ButtonHTMLAttributes<HTMLButtonElement> & { variant?: keyof typeof variants }) {
  return (
    <button
      type="button"
      className={cn("inline-flex items-center justify-center gap-2 rounded-lg px-3.5 py-1.5 font-medium transition disabled:opacity-45 disabled:pointer-events-none",
        variants[variant], className)}
      {...props}
    />
  );
}

export function Card({ className, children }: { className?: string; children: ReactNode }) {
  return <section className={cn("rounded-2xl border border-border bg-surface p-5 shadow-card", className)}>{children}</section>;
}

export function IconChip({ icon: Icon, tone = "accent", size = 18 }: { icon: LucideIcon; tone?: Tone; size?: number }) {
  return <span className={cn("grid size-9 shrink-0 place-items-center rounded-xl", soft[tone])}><Icon size={size} /></span>;
}

/** A card with a titled header. */
export function Section({ icon, tone, title, subtitle, action, className, children }:
  { icon?: LucideIcon; tone?: Tone; title: string; subtitle?: string; action?: ReactNode; className?: string; children: ReactNode }) {
  return (
    <Card className={className}>
      <header className="mb-3 flex flex-wrap items-center gap-3">
        {icon && <IconChip icon={icon} tone={tone} />}
        <div className="min-w-0 flex-1">
          <h2 className="text-base font-semibold leading-tight">{title}</h2>
          {subtitle && <p className="text-muted">{subtitle}</p>}
        </div>
        {action}
      </header>
      {children}
    </Card>
  );
}

export function Badge({ tone = "neutral", icon, children }: { tone?: Tone; icon?: LucideIcon | false; children: ReactNode }) {
  const Icon = icon === false ? null : icon ?? (tone === "neutral" || tone === "accent" ? null : toneIcon[tone]);
  return (
    <span className={cn("inline-flex items-center gap-1 whitespace-nowrap rounded-full px-2.5 py-0.5 text-xs font-medium", soft[tone])}>
      {Icon && <Icon size={12} />}{children}
    </span>
  );
}

export function Alert({ tone = "info", children, role = "status" }: { tone?: Tone; children: ReactNode; role?: "status" | "alert" }) {
  const Icon = toneIcon[tone];
  return (
    <div role={role} className={cn("flex items-start gap-3 rounded-xl px-4 py-3", soft[tone])}>
      <Icon size={18} className="mt-0.5 shrink-0" />
      <div className="min-w-0 flex-1 break-words text-fg">{children}</div>
    </div>
  );
}

export function Stat({ icon, tone, label, value, hint, onClick }:
  { icon: LucideIcon; tone?: Tone; label: string; value: ReactNode; hint?: ReactNode; onClick?: () => void }) {
  const body = (
    <>
      <IconChip icon={icon} tone={tone} />
      <span className="min-w-0 text-left">
        <span className="block text-muted">{label}</span>
        <span className="block truncate text-xl font-semibold tabular-nums">{value}</span>
        {hint && <span className="block truncate text-xs text-muted">{hint}</span>}
      </span>
    </>
  );
  const style = "flex items-center gap-3 rounded-2xl border border-border bg-surface p-4 shadow-card";
  return onClick
    ? <button type="button" onClick={onClick} className={cn(style, "transition hover:border-accent/60")}>{body}</button>
    : <div className={style}>{body}</div>;
}

export function Meter({ value, label, color = "var(--accent)" }: { value: number; label: string; color?: string }) {
  const percent = Math.max(0, Math.min(100, value));
  return (
    <div role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(percent)}
      className="h-2 overflow-hidden rounded-full bg-muted/15">
      <div className="h-full rounded-full transition-[width] duration-500" style={{ width: `${percent}%`, background: color }} />
    </div>
  );
}

export function Tabs<T extends string>({ value, options, onChange }:
  { value: T; options: { id: T; label: string; icon?: LucideIcon; count?: number }[]; onChange: (id: T) => void }) {
  return (
    <div role="tablist" className="flex w-fit max-w-full flex-wrap gap-1 rounded-xl border border-border bg-surface p-1">
      {options.map(({ id, label, icon: Icon, count }) => (
        <button key={id} type="button" role="tab" aria-selected={value === id} onClick={() => onChange(id)}
          className={cn("flex items-center gap-2 rounded-lg px-3 py-1.5 transition",
            value === id ? "bg-accent text-accent-fg font-semibold shadow-sm" : "text-muted hover:bg-surface-2 hover:text-fg")}>
          {Icon && <Icon size={15} />}{label}
          {count !== undefined && <span className="rounded-full bg-black/10 px-1.5 text-xs tabular-nums dark:bg-white/10">{count}</span>}
        </button>
      ))}
    </div>
  );
}

/** Both states written out, the current one filled in: nothing to guess. */
export function Choice({ label, options, value, onChange, disabled }:
  { label: string; options: { id: string; label: string }[]; value: string | null; onChange: (id: string) => void; disabled?: boolean }) {
  return (
    <div role="radiogroup" aria-label={label} className={cn("inline-flex rounded-xl border border-border bg-surface-2 p-1", disabled && "opacity-45")}>
      {options.map((option) => {
        const active = value === option.id;
        return (
          <button key={option.id} type="button" role="radio" aria-checked={active} disabled={disabled}
            onClick={() => !active && onChange(option.id)}
            className={cn("flex items-center gap-1.5 whitespace-nowrap rounded-lg px-3 py-1 text-sm transition",
              active ? "bg-accent text-accent-fg font-semibold shadow-sm" : "text-muted hover:text-fg")}>
            {active && <Check size={13} strokeWidth={3} />}{option.label}
          </button>
        );
      })}
    </div>
  );
}

export function Loading({ label }: { label: string }) {
  return <p role="status" className="flex items-center gap-2 py-6 text-muted"><LoaderCircle size={18} className="animate-spin text-accent" />{label}</p>;
}

export function Empty({ icon, children }: { icon: LucideIcon; children: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-2 py-8 text-center text-muted">
      <IconChip icon={icon} tone="neutral" />{children}
    </div>
  );
}

export function Checkbox({ checked, onChange, disabled, label }:
  { checked: boolean; onChange: (value: boolean) => void; disabled?: boolean; label: string }) {
  return (
    <CheckboxPrimitive.Root
      aria-label={label}
      checked={checked}
      disabled={disabled}
      onCheckedChange={(value) => onChange(value === true)}
      className="mt-0.5 grid size-5 shrink-0 place-items-center rounded-md border border-muted/60 data-[state=checked]:border-accent data-[state=checked]:bg-accent data-[state=checked]:text-accent-fg disabled:opacity-35"
    >
      <CheckboxPrimitive.Indicator><Check size={14} strokeWidth={3} /></CheckboxPrimitive.Indicator>
    </CheckboxPrimitive.Root>
  );
}

/** A switch that says in words which way it is. */
export function Switch({ checked, onChange, disabled, label, on, off }:
  { checked: boolean; onChange: (value: boolean) => void; disabled?: boolean; label: string; on?: string; off?: string }) {
  const t = useT();
  return (
    <span className={cn("flex shrink-0 items-center gap-2", disabled && "opacity-45")}>
      <span aria-hidden className={cn("min-w-24 text-right text-xs font-semibold", checked ? "text-good" : "text-muted")}>
        {checked ? on ?? t("state.on") : off ?? t("state.off")}
      </span>
      <SwitchPrimitive.Root
        aria-label={label}
        checked={checked}
        disabled={disabled}
        onCheckedChange={onChange}
        className="relative h-6 w-11 shrink-0 rounded-full bg-muted/40 transition data-[state=checked]:bg-good"
      >
        <SwitchPrimitive.Thumb className="block size-5 translate-x-0.5 rounded-full bg-white shadow transition data-[state=checked]:translate-x-[22px]" />
      </SwitchPrimitive.Root>
    </span>
  );
}

export function Dialog({ open, onClose, title, children }:
  { open: boolean; onClose: () => void; title: string; children: ReactNode }) {
  return (
    <DialogPrimitive.Root open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogPrimitive.Portal>
        <DialogPrimitive.Overlay className="fixed inset-0 z-20 bg-black/55 backdrop-blur-sm" />
        <DialogPrimitive.Content
          aria-describedby={undefined}
          className="fixed left-1/2 top-1/2 z-30 flex max-h-[80vh] w-[min(720px,92vw)] -translate-x-1/2 -translate-y-1/2 flex-col gap-4 rounded-2xl border border-border bg-surface p-6 text-fg shadow-2xl"
        >
          <DialogPrimitive.Title className="text-lg font-semibold">{title}</DialogPrimitive.Title>
          {children}
        </DialogPrimitive.Content>
      </DialogPrimitive.Portal>
    </DialogPrimitive.Root>
  );
}
