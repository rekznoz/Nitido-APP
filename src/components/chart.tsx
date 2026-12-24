import { Area, AreaChart, ResponsiveContainer, Tooltip, YAxis } from "recharts";
import { Card } from "./ui";

/** A percentage over time. */
export function Chart({ title, detail, values }: { title: string; detail: string; values: number[] }) {
  return (
    <Card>
      <div className="flex items-baseline justify-between gap-2">
        <h2 className="font-semibold">{title}</h2><span className="text-muted">{detail}</span>
      </div>
      <div className="h-24">
        <ResponsiveContainer>
          <AreaChart data={values.map((value) => ({ value }))}>
            <YAxis hide domain={[0, 100]} />
            <Tooltip formatter={(value) => `${Math.round(Number(value))} %`} labelFormatter={() => title} />
            <Area dataKey="value" name={title} stroke="var(--accent)" fill="var(--accent)" fillOpacity={0.15} isAnimationActive={false} />
          </AreaChart>
        </ResponsiveContainer>
      </div>
    </Card>
  );
}
