const SECOND = 1000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;

/** Round steps only: a line of the chart always reads as a plain duration. */
const STEPS = [
  ...[5, 10, 15, 30].map((value) => value * SECOND),
  ...[1, 2, 5, 10, 15, 30].map((value) => value * MINUTE),
  ...[1, 2, 3, 4, 5, 6, 10, 20, 25, 50, 100, 200, 250].map((value) => value * HOUR),
];
const LINES = 4;

/** The lines of the chart, from 0 to just above the highest bar. */
export function axis(highest: number): number[] {
  if (highest <= 0) return [0];
  const step = STEPS.find((one) => one * LINES >= highest) ?? highest / LINES;
  const lines = Math.ceil(highest / step);
  return Array.from({ length: lines + 1 }, (_, index) => index * step);
}

/** "0", "30 s", "15 min", "4 h" or "1 h 30" */
export function axisLabel(ms: number): string {
  if (ms === 0) return "0";
  if (ms < MINUTE) return `${ms / SECOND}\u00a0s`;
  if (ms < HOUR) return `${ms / MINUTE}\u00a0min`;
  const minutes = (ms % HOUR) / MINUTE;
  const hours = Math.floor(ms / HOUR);
  return minutes === 0
    ? `${hours}\u00a0h`
    : `${hours}\u00a0h\u00a0${String(Math.round(minutes)).padStart(2, "0")}`;
}

/** Width of the total in ems of its own size, to make it fit its place. Same
 *  proportions as in `.total`: figures all have the same width, units are at
 *  0.65 with their margins. */
export function widthInEms(parts: string[]): number {
  return parts.reduce((width, part, index) => {
    if (index % 2 === 0) {
      return width + [...part].length * 0.58;
    }
    const letters = part === "min" ? 1.76 : 0.62;
    return width + letters * 0.65 + 0.44 * 0.65;
  }, 0.05);
}
