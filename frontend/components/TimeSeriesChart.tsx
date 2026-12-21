import { Area, CartesianGrid, ComposedChart, Line, ReferenceLine, XAxis, YAxis } from "recharts";
import { Card } from "components/ui/card";
import { ChartContainer, ChartTooltip } from "components/ui/chart";
import { cn } from "lib/utils";

export type ChartSeries = {
  key: string;
  label: string;
  color: string;
  tooltipOnly?: boolean;
};

export type ChartPoint = { t: number } & Record<string, number | null>;

type Props = {
  title: string;
  points: ChartPoint[];
  series: ChartSeries[];
  domain: [number, number];
  ticks: number[];
  formatTick: (time: number) => string;
  formatTime: (time: number) => string;
  formatValue: (value: number) => string;
  formatAxis: (value: number) => string;
  reference?: { value: number; label: string };
  className?: string;
};

const Y_INTERVALS = 4;

const niceTicks = (max: number) => {
  if (max <= 0) return [0, 1];
  const rough = max / Y_INTERVALS;
  const magnitude = 10 ** Math.floor(Math.log10(rough));
  const step = ([1, 2, 2.5, 5, 10].find((factor) => factor * magnitude >= rough) ?? 10) * magnitude;
  return Array.from({ length: Math.ceil(max / step) + 1 }, (_, index) => Number((index * step).toFixed(10)));
};

function LineKey({ color }: { color: string }) {
  return <span className="h-0.5 w-3 shrink-0 rounded-full" style={{ backgroundColor: color }} />;
}

export default function TimeSeriesChart({
  title,
  points,
  series,
  domain,
  ticks,
  formatTick,
  formatTime,
  formatValue,
  formatAxis,
  reference,
  className,
}: Props) {
  const plotted = series.filter((item) => !item.tooltipOnly);
  const highest = Math.max(
    reference?.value ?? 0,
    ...points.flatMap((point) => plotted.map((item) => point[item.key] ?? 0))
  );
  const yTicks = niceTicks(highest);
  const latest = (key: string) => points.findLast((point) => point[key] != null)?.[key] ?? null;

  return (
    <Card className={cn("p-5", className)}>
      <div className="mb-4 flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h3 className="text-sm font-semibold text-foreground">{title}</h3>
        <div className="flex items-center gap-4 text-sm">
          {plotted.map((item) => {
            const value = latest(item.key);
            return (
              <span key={item.key} className="flex items-center gap-1.5">
                {plotted.length > 1 && (
                  <>
                    <LineKey color={item.color} />
                    <span className="text-muted-foreground">{item.label}</span>
                  </>
                )}
                <span className="font-semibold text-foreground">{value == null ? "—" : formatValue(value)}</span>
              </span>
            );
          })}
        </div>
      </div>
      <ChartContainer config={{}} className="aspect-auto h-44 w-full">
        <ComposedChart data={points} margin={{ top: 8, right: 8, bottom: 0, left: 0 }}>
          <CartesianGrid vertical={false} />
          <XAxis
            dataKey="t"
            type="number"
            scale="time"
            domain={domain}
            ticks={ticks}
            tickFormatter={formatTick}
            tickLine={false}
            axisLine={false}
            tickMargin={8}
            minTickGap={16}
          />
          <YAxis
            width="auto"
            ticks={yTicks}
            tickFormatter={formatAxis}
            tickLine={false}
            axisLine={false}
            tickMargin={4}
            domain={[0, yTicks[yTicks.length - 1]]}
          />
          <ChartTooltip
            cursor={{ stroke: "var(--input)", strokeWidth: 1 }}
            isAnimationActive={false}
            content={({ active, payload }) => {
              const point = payload?.[0]?.payload as ChartPoint | undefined;
              const rows = series.filter((item) => point?.[item.key] != null);
              if (!active || !point || rows.length === 0) return null;
              return (
                <div className="rounded-lg border bg-popover px-3 py-2 text-xs shadow-md">
                  <p className="mb-1.5 text-muted-foreground">{formatTime(point.t)}</p>
                  <div className="grid gap-1">
                    {rows.map((item) => (
                      <div key={item.key} className="flex items-center gap-2">
                        <LineKey color={item.tooltipOnly ? "transparent" : item.color} />
                        <span className="font-semibold text-foreground tabular-nums">
                          {formatValue(point[item.key] as number)}
                        </span>
                        <span className="text-muted-foreground">{item.label}</span>
                      </div>
                    ))}
                  </div>
                </div>
              );
            }}
          />
          {reference && (
            <ReferenceLine
              y={reference.value}
              stroke="var(--muted-foreground)"
              strokeWidth={1.5}
              strokeDasharray="6 4"
              label={{
                value: reference.label,
                position: "insideTopRight",
                fill: "var(--muted-foreground)",
                fontSize: 12,
              }}
            />
          )}
          {plotted.map((item) =>
            plotted.length === 1 ? (
              <Area
                key={item.key}
                dataKey={item.key}
                name={item.label}
                type="linear"
                stroke={item.color}
                strokeWidth={2}
                strokeLinejoin="round"
                strokeLinecap="round"
                fill={item.color}
                fillOpacity={0.1}
                dot={false}
                activeDot={{ r: 4, stroke: "var(--card)", strokeWidth: 2 }}
                isAnimationActive={false}
              />
            ) : (
              <Line
                key={item.key}
                dataKey={item.key}
                name={item.label}
                type="linear"
                stroke={item.color}
                strokeWidth={2}
                strokeLinejoin="round"
                strokeLinecap="round"
                dot={false}
                activeDot={{ r: 4, stroke: "var(--card)", strokeWidth: 2 }}
                isAnimationActive={false}
              />
            )
          )}
        </ComposedChart>
      </ChartContainer>
    </Card>
  );
}
