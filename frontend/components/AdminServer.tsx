import React from "react";
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import dayjs from "dayjs";
import { AdminRateLimit, AdminSystem, AdminSystemSample } from "@birdplan/shared";
import { Alert } from "components/ui/alert";
import { Badge } from "components/ui/badge";
import { Card } from "components/ui/card";
import EmptyState from "components/EmptyState";
import LoadingState from "components/LoadingState";
import SegmentedControl from "components/SegmentedControl";
import TimeSeriesChart, { ChartPoint } from "components/TimeSeriesChart";
import { byteScale, formatBytes } from "lib/helpers";
import { cn } from "lib/utils";

type Range = "1h" | "24h" | "7d" | "30d";

type RangeConfig = {
  value: Range;
  label: string;
  bucketSeconds: number;
  resolution: string;
  tickStep: [number, dayjs.ManipulateType];
  tickAnchor: dayjs.OpUnitType;
  tickFormat: string;
};

const ranges: RangeConfig[] = [
  {
    value: "1h",
    label: "1 hour",
    bucketSeconds: 60,
    resolution: "1-minute samples",
    tickStep: [10, "minute"],
    tickAnchor: "hour",
    tickFormat: "h:mm A",
  },
  {
    value: "24h",
    label: "24 hours",
    bucketSeconds: 300,
    resolution: "5-minute averages",
    tickStep: [4, "hour"],
    tickAnchor: "day",
    tickFormat: "h A",
  },
  {
    value: "7d",
    label: "7 days",
    bucketSeconds: 1800,
    resolution: "30-minute averages",
    tickStep: [1, "day"],
    tickAnchor: "day",
    tickFormat: "ddd D",
  },
  {
    value: "30d",
    label: "30 days",
    bucketSeconds: 7200,
    resolution: "2-hour averages",
    tickStep: [5, "day"],
    tickAnchor: "day",
    tickFormat: "MMM D",
  },
];

const STALE_AFTER_MINUTES = 3;
const GAP_BUCKETS = 2.5;

const series = {
  primary: "var(--chart-1)",
  secondary: "var(--chart-2)",
};

const buildTicks = (from: number, to: number, config: RangeConfig) => {
  const ticks: number[] = [];
  let tick = dayjs(from).startOf(config.tickAnchor);
  while (tick.valueOf() <= to) {
    if (tick.valueOf() >= from) ticks.push(tick.valueOf());
    tick = tick.add(...config.tickStep);
  }
  return ticks;
};

const buildPoints = (
  samples: AdminSystemSample[],
  bucketMs: number,
  pick: (sample: AdminSystemSample) => Record<string, number | null>
) => {
  const points: ChartPoint[] = [];
  let previous: number | null = null;
  for (const sample of samples) {
    const t = dayjs(sample.at).valueOf();
    const values = pick(sample);
    if (previous != null && t - previous > bucketMs * GAP_BUCKETS) {
      const gap = Object.fromEntries(Object.keys(values).map((key) => [key, null]));
      points.push({ ...gap, t: previous + bucketMs } as ChartPoint);
    }
    points.push({ ...values, t } as ChartPoint);
    previous = t;
  }
  return points;
};

const maxOf = (values: (number | null)[]) => Math.max(0, ...values.map((value) => value ?? 0));

const formatScaled = (value: number) =>
  value >= 100 ? Math.round(value).toString() : value.toFixed(value >= 10 ? 1 : 2);

const formatPercent = (value: number) => `${value.toFixed(1)}%`;

const formatDuration = (ms: number) => {
  const minutes = Math.max(0, Math.floor(ms / 60000));
  const days = Math.floor(minutes / 1440);
  const hours = Math.floor((minutes % 1440) / 60);
  if (days) return `${days}d ${hours}h`;
  if (hours) return `${hours}h ${minutes % 60}m`;
  return `${minutes}m`;
};

const formatWindow = (ms: number) => {
  const seconds = ms / 1000;
  if (seconds < 60) return `${seconds}s`;
  if (seconds < 3600) return `${seconds / 60}m`;
  return `${seconds / 3600}h`;
};

const meterTones = {
  normal: { track: "bg-primary/15", fill: "bg-primary" },
  warning: { track: "bg-warning/20", fill: "bg-warning" },
  critical: { track: "bg-destructive/15", fill: "bg-destructive" },
};

function Meter({ percent }: { percent: number }) {
  const tone = percent >= 90 ? meterTones.critical : percent >= 75 ? meterTones.warning : meterTones.normal;
  return (
    <div className={cn("mt-3 h-1.5 overflow-hidden rounded-full", tone.track)}>
      <div className={cn("h-full rounded-full", tone.fill)} style={{ width: `${Math.min(100, percent)}%` }} />
    </div>
  );
}

function MetricTile({
  label,
  value,
  detail,
  percent,
}: {
  label: string;
  value: string;
  detail: string;
  percent?: number;
}) {
  return (
    <Card className="p-5">
      <p className="text-sm text-muted-foreground">{label}</p>
      <p className="mt-1 text-2xl font-bold text-foreground">{value}</p>
      {percent != null && <Meter percent={percent} />}
      <p className="mt-2 text-xs text-muted-foreground">{detail}</p>
    </Card>
  );
}

function SectionCard({
  title,
  detail,
  children,
}: {
  title: string;
  detail?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <Card className="overflow-hidden">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 p-5">
        <h3 className="text-sm font-semibold text-foreground">{title}</h3>
        {detail && <p className="text-sm text-muted-foreground">{detail}</p>}
      </div>
      <div className="overflow-x-auto">{children}</div>
    </Card>
  );
}

function RateLimitRow({ row }: { row: AdminRateLimit }) {
  const throttled = row.limit != null && row.count > row.limit;
  return (
    <tr className="hover:bg-muted/50">
      <td className="px-5 py-3">
        <p className="text-foreground">{row.action.replaceAll("_", " ")}</p>
        <p className="text-xs text-muted-foreground break-all">
          {row.scopeType} · {row.scopeValue}
        </p>
      </td>
      <td className="px-5 py-3 whitespace-nowrap text-secondary-foreground tabular-nums">
        {row.count.toLocaleString()}
        {row.limit != null && <span className="text-muted-foreground"> / {row.limit.toLocaleString()}</span>}
        <span className="text-muted-foreground"> per {formatWindow(row.windowMs)}</span>
      </td>
      <td className="px-5 py-3 text-right whitespace-nowrap">
        {throttled ? (
          <Badge variant="destructive">Throttled</Badge>
        ) : (
          <span className="text-muted-foreground">Resets {dayjs(row.expiresAt).format("h:mm A")}</span>
        )}
      </td>
    </tr>
  );
}

function Charts({ data, config }: { data: AdminSystem; config: RangeConfig }) {
  const { samples } = data;
  const bucketMs = data.bucketSeconds * 1000;
  const from = dayjs(data.from).valueOf();
  const to = dayjs(data.to).valueOf();
  const averaged = data.bucketSeconds > 60;

  const memoryTotal = maxOf(samples.map((sample) => sample.memoryTotalBytes));
  const diskTotal = maxOf(samples.map((sample) => sample.diskTotalBytes));
  const memory = byteScale(memoryTotal);
  const disk = byteScale(diskTotal);
  const processMemory = byteScale(maxOf(samples.map((sample) => sample.processMemoryBytes)));
  const database = byteScale(maxOf(samples.map((sample) => sample.databaseBytes)));
  const network = byteScale(
    maxOf(samples.flatMap((sample) => [sample.networkRxBytesPerSec, sample.networkTxBytesPerSec]))
  );

  const shared = {
    domain: [from, to] as [number, number],
    ticks: buildTicks(from, to, config),
    formatTick: (time: number) => dayjs(time).format(config.tickFormat),
    formatTime: (time: number) => dayjs(time).format("ddd, MMM D · h:mm A"),
  };
  const points = (pick: (sample: AdminSystemSample) => Record<string, number | null>) =>
    buildPoints(samples, bucketMs, pick);
  const scaled = (scale: { unit: string }, suffix = "") => ({
    formatValue: (value: number) => `${formatScaled(value)} ${scale.unit}${suffix}`,
    formatAxis: (value: number) => `${value} ${scale.unit}${suffix}`,
  });

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
      <TimeSeriesChart
        title="CPU"
        {...shared}
        points={points((sample) => ({
          server: sample.cpuPercent,
          api: sample.processCpuPercent,
          ...(averaged && { peak: sample.cpuPeakPercent }),
        }))}
        series={[
          { key: "server", label: "Server", color: series.primary },
          { key: "api", label: "API", color: series.secondary },
          { key: "peak", label: "Server peak", color: series.primary, tooltipOnly: true },
        ]}
        formatValue={formatPercent}
        formatAxis={(value) => `${value}%`}
      />
      <TimeSeriesChart
        title="Memory"
        {...shared}
        points={points((sample) => ({ used: sample.memoryUsedBytes / memory.divisor }))}
        series={[{ key: "used", label: "Used", color: series.primary }]}
        reference={{
          value: memoryTotal / memory.divisor,
          label: `${formatBytes(memoryTotal)} installed`,
        }}
        {...scaled(memory)}
      />
      <TimeSeriesChart
        title="Network"
        {...shared}
        points={points((sample) => ({
          received: sample.networkRxBytesPerSec / network.divisor,
          sent: sample.networkTxBytesPerSec / network.divisor,
        }))}
        series={[
          { key: "received", label: "In", color: series.primary },
          { key: "sent", label: "Out", color: series.secondary },
        ]}
        {...scaled(network, "/s")}
      />
      <TimeSeriesChart
        title="API memory"
        {...shared}
        points={points((sample) => ({ used: sample.processMemoryBytes / processMemory.divisor }))}
        series={[{ key: "used", label: "Used", color: series.primary }]}
        {...scaled(processMemory)}
      />
      {diskTotal > 0 && (
        <TimeSeriesChart
          title="Disk"
          {...shared}
          points={points((sample) => ({
            used: sample.diskUsedBytes == null ? null : sample.diskUsedBytes / disk.divisor,
          }))}
          series={[{ key: "used", label: "Used", color: series.primary }]}
          reference={{ value: diskTotal / disk.divisor, label: `${formatBytes(diskTotal)} capacity` }}
          {...scaled(disk)}
        />
      )}
      <TimeSeriesChart
        title="Database size"
        {...shared}
        points={points((sample) => ({ size: sample.databaseBytes / database.divisor }))}
        series={[{ key: "size", label: "Size", color: series.primary }]}
        {...scaled(database)}
      />
    </div>
  );
}

export default function AdminServer() {
  const [range, setRange] = React.useState<Range>("24h");
  const { data, isLoading, error, refetch, isPlaceholderData } = useQuery<AdminSystem>({
    queryKey: ["/admin/system", { range }],
    refetchInterval: 60 * 1000,
    placeholderData: keepPreviousData,
  });

  if (error && !data) {
    return <EmptyState variant="destructive" title="Error loading server metrics" onRetry={() => refetch()} />;
  }
  if (isLoading || !data) return <LoadingState className="py-16" />;

  const { latest } = data;
  const config = ranges.find((item) => item.bucketSeconds === data.bucketSeconds) ?? ranges[1];
  const isStale = !!latest && dayjs(data.to).diff(latest.at, "minute") >= STALE_AFTER_MINUTES;
  const memoryPercent = latest ? (latest.memoryUsedBytes / latest.memoryTotalBytes) * 100 : 0;
  const diskPercent =
    latest?.diskUsedBytes != null && latest.diskTotalBytes
      ? (latest.diskUsedBytes / latest.diskTotalBytes) * 100
      : null;
  const tables = [...data.database.tables].sort((a, b) => b.rows - a.rows);

  return (
    <div className="flex flex-col gap-6">
      {isStale && latest && (
        <Alert variant="warning">
          No sample since {dayjs(latest.at).format("MMM D, h:mm A")}. The figures below are out of date.
        </Alert>
      )}

      {latest ? (
        <>
          <div className="grid grid-cols-2 gap-4 lg:grid-cols-5">
            <MetricTile
              label="CPU"
              value={formatPercent(latest.cpuPercent)}
              detail={[
                latest.loadAverage != null && `Load ${latest.loadAverage.toFixed(2)}`,
                `${data.cpuCount} ${data.cpuCount === 1 ? "core" : "cores"}`,
              ]
                .filter(Boolean)
                .join(" · ")}
            />
            <MetricTile
              label="Memory"
              value={formatBytes(latest.memoryUsedBytes)}
              percent={memoryPercent}
              detail={`${Math.round(memoryPercent)}% of ${formatBytes(latest.memoryTotalBytes)}`}
            />
            <MetricTile
              label="Disk"
              value={latest.diskUsedBytes == null ? "—" : formatBytes(latest.diskUsedBytes)}
              percent={diskPercent ?? undefined}
              detail={
                diskPercent == null || latest.diskTotalBytes == null
                  ? "Not available"
                  : `${Math.round(diskPercent)}% of ${formatBytes(latest.diskTotalBytes)}`
              }
            />
            <MetricTile
              label="Database"
              value={formatBytes(data.database.sizeBytes)}
              detail={`WAL ${formatBytes(data.database.walBytes)}`}
            />
            <MetricTile
              label="Uptime"
              value={formatDuration(dayjs(data.to).diff(data.startedAt))}
              detail={`Since ${dayjs(data.startedAt).format("MMM D, h:mm A")}`}
            />
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3">
            <SegmentedControl options={ranges} value={range} onChange={setRange} />
            <p className="text-xs text-muted-foreground">
              {config.resolution} · last sample {dayjs(latest.at).format("h:mm A")} · kept {data.retentionDays} days
            </p>
          </div>

          <div className={cn("transition-opacity", isPlaceholderData && "opacity-60")}>
            <Charts data={data} config={config} />
          </div>
        </>
      ) : (
        <EmptyState
          title="Collecting the first sample"
          description="The server is sampled once a minute. Charts appear here after the first sample."
        />
      )}

      <div className="grid grid-cols-1 items-start gap-4 lg:grid-cols-2">
        <SectionCard
          title="Database tables"
          detail={`${formatBytes(data.database.sizeBytes + data.database.walBytes)} on disk`}
        >
          <table className="w-full text-sm">
            <thead className="border-y border-border bg-muted text-muted-foreground">
              <tr>
                <th className="px-5 py-3 text-left font-medium">Table</th>
                <th className="px-5 py-3 text-right font-medium">Rows</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {tables.map((table) => (
                <tr key={table.name} className="hover:bg-muted/50">
                  <td className="px-5 py-3 font-mono text-xs text-secondary-foreground">{table.name}</td>
                  <td className="px-5 py-3 text-right text-foreground tabular-nums">{table.rows.toLocaleString()}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </SectionCard>

        <SectionCard title="Rate limits" detail="Active windows, busiest first">
          <table className="w-full text-sm">
            <thead className="border-y border-border bg-muted text-muted-foreground">
              <tr>
                <th className="px-5 py-3 text-left font-medium">Action</th>
                <th className="px-5 py-3 text-left font-medium">Hits</th>
                <th className="px-5 py-3 text-right font-medium">Status</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {data.rateLimits.map((row) => (
                <RateLimitRow key={`${row.action}-${row.scopeType}-${row.scopeValue}-${row.windowMs}`} row={row} />
              ))}
              {data.rateLimits.length === 0 && (
                <tr>
                  <td colSpan={3} className="px-5 py-8 text-center text-muted-foreground">
                    No one is being rate limited right now
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </SectionCard>
      </div>
    </div>
  );
}
