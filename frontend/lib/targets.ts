export function getMonthRange(startMonth: number, endMonth: number): number[] {
  const months: number[] = [];
  let m = startMonth;
  while (true) {
    months.push(m);
    if (m === endMonth) break;
    m = m === 12 ? 1 : m + 1;
  }
  return months;
}

export function computeFrequency(obs: number[], samples: number[], months: number[]): number {
  const totalObs = months.reduce((sum, m) => sum + (obs[m - 1] || 0), 0);
  const totalSamples = months.reduce((sum, m) => sum + (samples[m - 1] || 0), 0);
  if (totalSamples === 0) return 0;
  return Number(((totalObs / totalSamples) * 100).toFixed(1));
}

export function isMonthInRange(month: number, start?: number, end?: number): boolean {
  if (!start || !end) return false;
  const range = getMonthRange(start, end);
  return range.length <= 6 && range.includes(month);
}

const FREQUENCY_POINTS = [0, 0.5, 1, 5, 10, 20, 30, 40, 60, 100];
const LINEAR_BLEND = 0.4;

export function frequencyFraction(percent: number): number {
  if (percent <= 0) return 0;
  const clamped = Math.min(percent, 100);
  const upper = FREQUENCY_POINTS.findIndex((p) => clamped <= p);
  const lo = FREQUENCY_POINTS[upper - 1];
  const hi = FREQUENCY_POINTS[upper];
  const t = (clamped - lo) / (hi - lo);
  const curved = (upper - 1 + t) / (FREQUENCY_POINTS.length - 1);
  return curved * (1 - LINEAR_BLEND) + (clamped / 100) * LINEAR_BLEND;
}
