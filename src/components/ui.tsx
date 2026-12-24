// Small components following the shadcn/ui pattern: Radix primitives styled with Tailwind.
import { Check } from "lucide-react";
import { Checkbox as CheckboxPrimitive, Dialog as DialogPrimitive, Switch as SwitchPrimitive } from "radix-ui";
import type { ButtonHTMLAttributes, ReactNode } from "react";

export const cn = (...classes: (string | false | null | undefined)[]) => classes.filter(Boolean).join(" ");

const variants = {
  primary: "bg-accent text-accent-fg hover:opacity-90",
  outline: "border border-border bg-surface hover:bg-bg",
  link: "text-accent underline-offset-4 hover:underline !px-0 !py-0",
};

export function Button({ variant = "outline", className, ...props }:
  ButtonHTMLAttributes<HTMLButtonElement> & { variant?: keyof typeof variants }) {
  return (
    <button
      type="button"
      className={cn("rounded-md px-3.5 py-1.5 font-medium transition disabled:opacity-45 disabled:pointer-events-none",
        variants[variant], className)}
      {...props}
    />
  );
}

export function Card({ className, children }: { className?: string; children: ReactNode }) {
  return <section className={cn("rounded-lg border border-border bg-surface p-4", className)}>{children}</section>;
}

export function Checkbox({ checked, onChange, disabled, label }:
  { checked: boolean; onChange: (value: boolean) => void; disabled?: boolean; label: string }) {
  return (
    <CheckboxPrimitive.Root
      aria-label={label}
      checked={checked}
      disabled={disabled}
      onCheckedChange={(value) => onChange(value === true)}
      className="mt-0.5 grid size-5 shrink-0 place-items-center rounded border border-muted data-[state=checked]:border-accent data-[state=checked]:bg-accent data-[state=checked]:text-accent-fg disabled:opacity-35"
    >
      <CheckboxPrimitive.Indicator><Check size={14} strokeWidth={3} /></CheckboxPrimitive.Indicator>
    </CheckboxPrimitive.Root>
  );
}

export function Switch({ checked, onChange, disabled, label }:
  { checked: boolean; onChange: (value: boolean) => void; disabled?: boolean; label: string }) {
  return (
    <SwitchPrimitive.Root
      aria-label={label}
      checked={checked}
      disabled={disabled}
      onCheckedChange={onChange}
      className="relative h-5 w-10 shrink-0 rounded-full bg-muted/50 transition data-[state=checked]:bg-accent disabled:opacity-35"
    >
      <SwitchPrimitive.Thumb className="block size-4 translate-x-0.5 rounded-full bg-white shadow transition data-[state=checked]:translate-x-[22px]" />
    </SwitchPrimitive.Root>
  );
}

export function Dialog({ open, onClose, title, children }:
  { open: boolean; onClose: () => void; title: string; children: ReactNode }) {
  return (
    <DialogPrimitive.Root open={open} onOpenChange={(value) => !value && onClose()}>
      <DialogPrimitive.Portal>
        <DialogPrimitive.Overlay className="fixed inset-0 z-20 bg-black/50" />
        <DialogPrimitive.Content
          aria-describedby={undefined}
          className="fixed left-1/2 top-1/2 z-30 flex max-h-[80vh] w-[min(720px,92vw)] -translate-x-1/2 -translate-y-1/2 flex-col gap-4 rounded-xl border border-border bg-surface p-5 text-fg shadow-2xl"
        >
          <DialogPrimitive.Title className="text-lg font-semibold">{title}</DialogPrimitive.Title>
          {children}
        </DialogPrimitive.Content>
      </DialogPrimitive.Portal>
    </DialogPrimitive.Root>
  );
}
