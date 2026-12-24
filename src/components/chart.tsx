import type { LucideIcon } from "lucide-react";
import { useId } from "react";
import { Area, AreaChart, CartesianGrid, Cell, Pie, PieChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { Card, IconChip } from "./ui";

export const series = ["var(--s1)", "var(--s2)", "var(--s3)", "var(--s4)", "var(--s5)", "var(--s6)", "var(--s7)", "var(--s8)"];

const tooltipStyle = {
  contentStyle: { background: "var(--surface)", border: "1px solid var(--border)", borderRadius: 10, color: "var(--fg)" },
  itemStyle: { color: "var(--fg)" },
  labelStyle: { color: "var(--muted)" },
};

/** A percentage over the last minute of readings. */
export function Chart({ title, detail, values, color = "var(--accent)", icon }:
  { title: string; detail: string; values: number[]; color?: string; icon?: LucideIcon }) {
  const gradient = useId();
  return (
    <Card>
      <div className="mb-2 flex items-center gap-3">
        {icon && <IconChip icon={icon} />}
        <div className="min-w-0 flex-1">
          <h2 className="truncate font-semibold" title={title}>{title}</h2>
          <div className="truncate text-muted">{detail}</div>
        </div>
        <span className="text-2xl font-semibold tabular-nums">{Math.round(values.at(-1) ?? 0)}<span className="text-sm text-muted"> %</span></span>
      </div>
      <div className="h-28">
        <ResponsiveContainer>
          <AreaChart data={values.map((value) => ({ value }))} margin={{ left: 0, right: 0, top: 4, bottom: 0 }}>
            <defs>
              <linearGradient id={gradient} x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" stopColor={color} stopOpacity={0.35} /><stop offset="1" stopColor={color} stopOpacity={0.02} />
              </linearGradient>
            </defs>
            <CartesianGrid vertical={false} stroke="var(--border)" />
            <XAxis hide />
            <YAxis hide domain={[0, 100]} ticks={[0, 50, 100]} />
            <Tooltip {...tooltipStyle} formatter={(value) => `${Math.round(Number(value))} %`} labelFormatter={() => title} />
            <Area dataKey="value" name={title} stroke={color} strokeWidth={2} fill={`url(#${gradient})`} isAnimationActive={false} />
          </AreaChart>
        </ResponsiveContainer>
      </div>
    </Card>
  );
}

/** A full circle filled up to `value` per cent. */
export function Ring({ value, label, caption, color = "var(--accent)", size = 112 }:
  { value: number; label: string; caption?: string; color?: string; size?: number }) {
  const percent = Math.max(0, Math.min(100, value));
  return (
    <figure className="flex flex-col items-center gap-1 text-center">
      <svg width={size} height={size} viewBox="0 0 100 100" role="img" aria-label={`${label}: ${Math.round(percent)} %`}>
        <circle cx="50" cy="50" r="42" fill="none" stroke="var(--border)" strokeWidth="9" />
        <circle cx="50" cy="50" r="42" fill="none" stroke={color} strokeWidth="9" strokeLinecap="round" pathLength="100"
          strokeDasharray={`${percent} 100`} transform="rotate(-90 50 50)" style={{ transition: "stroke-dasharray .5s" }} />
        <text x="50" y="51" textAnchor="middle" dominantBaseline="middle" fontSize="21" fontWeight="600" fill="var(--fg)">{Math.round(percent)}%</text>
      </svg>
      <figcaption>
        <div className="font-semibold">{label}</div>
        {caption && <div className="text-xs text-muted">{caption}</div>}
      </figcaption>
    </figure>
  );
}

export interface Part { name: string; value: number; color: string }

/** Parts of a whole, with every value written in the legend. */
export function Donut({ parts, total, caption, format }:
  { parts: Part[]; total: string; caption: string; format: (value: number) => string }) {
  const shown = parts.filter((p) => p.value > 0);
  return (
    <div className="flex flex-wrap items-center gap-6">
      <div className="relative size-44 shrink-0">
        <ResponsiveContainer>
          <PieChart>
            <Pie data={shown} dataKey="value" nameKey="name" innerRadius="68%" outerRadius="100%" paddingAngle={shown.length > 1 ? 2 : 0} stroke="none" isAnimationActive={false}>
              {shown.map((part) => <Cell key={part.name} fill={part.color} />)}
            </Pie>
            <Tooltip {...tooltipStyle} formatter={(value) => format(Number(value))} />
          </PieChart>
        </ResponsiveContainer>
        <div className="pointer-events-none absolute inset-0 grid place-content-center text-center">
          <div className="text-lg font-semibold tabular-nums">{total}</div>
          <div className="text-xs text-muted">{caption}</div>
        </div>
      </div>
      <ul className="min-w-52 flex-1 space-y-1.5">
        {shown.map((part) => (
          <li key={part.name} className="flex items-center gap-2">
            <span className="size-2.5 shrink-0 rounded-sm" style={{ background: part.color }} />
            <span className="min-w-0 flex-1 truncate">{part.name}</span>
            <span className="tabular-nums text-muted">{format(part.value)}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Horizontal bars, one hue, largest first; each with its value written. */
export function Bars({ items, format, color = "var(--accent)" }:
  { items: { name: string; value: number }[]; format: (value: number) => string; color?: string }) {
  const most = Math.max(1, ...items.map((i) => i.value));
  return (
    <ul className="space-y-2.5">
      {items.map((item) => (
        <li key={item.name}>
          <div className="mb-1 flex justify-between gap-3">
            <span className="truncate" title={item.name}>{item.name}</span>
            <span className="shrink-0 tabular-nums text-muted">{format(item.value)}</span>
          </div>
          <div className="h-2 rounded-full bg-muted/15">
            <div className="h-full rounded-full" style={{ width: `${(100 * item.value) / most}%`, background: color }} />
          </div>
        </li>
      ))}
    </ul>
  );
}
