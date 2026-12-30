/** Rounded down, for display only: Rust keeps the exact duration. */
export function formatDuration(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  const pad = (value: number) => String(value).padStart(2, "0");
  if (hours > 0) return `${hours} h ${pad(minutes % 60)} min`;
  if (minutes > 0) return `${minutes} min ${pad(seconds % 60)} s`;
  return `${seconds} s`;
}

const NBSP = "\u00a0";
const two = (value: number) => String(value).padStart(2, "0");
const thousands = (value: number) =>
  String(value).replace(/\B(?=(\d{3})+$)/g, NBSP);

/** "18", "h", "42": figures and units apart, to draw them differently. */
export function durationParts(ms: number): string[] {
  const seconds = Math.floor(ms / 1000);
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  if (hours > 0) return [thousands(hours), "h", two(minutes % 60)];
  if (minutes > 0) return [String(minutes), "min"];
  return seconds > 0 ? [String(seconds), "s"] : ["0", "h"];
}

/** "18 h 42", "42 min" or "45 s". */
export const shortDuration = (ms: number) => durationParts(ms).join(NBSP);

/** "1 h 43 min 12 s": every second that was counted. */
export function exactDuration(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  const parts = [
    [Math.floor(seconds / 3600), "h"],
    [Math.floor(seconds / 60) % 60, "min"],
    [seconds % 60, "s"],
  ] as const;
  const said = parts.filter(([value]) => value > 0);
  return (said.length > 0 ? said : [[0, "s"] as const])
    .map(([value, unit]) => `${thousands(value)}${NBSP}${unit}`)
    .join(" ");
}

/** "01:10:00" */
export function clock(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  return [seconds / 3600, (seconds / 60) % 60, seconds % 60]
    .map((value) => two(Math.floor(value)))
    .join(":");
}

export const percentText = (percent: number) =>
  percent === 0 ? `<${NBSP}1${NBSP}%` : `${percent}${NBSP}%`;

export const count = (value: number, one: string, many: string) =>
  `${thousands(value)}${NBSP}${value > 1 ? many : one}`;

const dayFormat = (options: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat("fr-FR", { ...options, timeZone: "UTC" });
const longMonth = dayFormat({ month: "long" });
const shortMonth = dayFormat({ month: "short" });
const shortWeekday = dayFormat({ weekday: "short" });
const longWeekday = dayFormat({ weekday: "long" });

/** A local day sent by Rust, whose hour must never matter. */
const parse = (day: string) => new Date(`${day}T00:00:00Z`);
const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
const dayNumber = (date: Date) =>
  date.getUTCDate() === 1 ? "1er" : String(date.getUTCDate());

/** "1er décembre 2026" */
export function longDay(day: string): string {
  const date = parse(day);
  return `${dayNumber(date)} ${longMonth.format(date)} ${date.getUTCFullYear()}`;
}

/** "7 – 13 décembre 2026", with only what differs said twice. */
export function dayRange(from: string, to: string): string {
  const [first, last] = [parse(from), parse(to)];
  const sameYear = first.getUTCFullYear() === last.getUTCFullYear();
  const sameMonth = sameYear && first.getUTCMonth() === last.getUTCMonth();
  const start = sameMonth
    ? dayNumber(first)
    : sameYear
      ? `${dayNumber(first)} ${longMonth.format(first)}`
      : longDay(from);
  return `${start} – ${longDay(to)}`;
}

/** Under a bar: "Lun." for a week, "Déc" for a year, some days of a month. */
export function barLabel(start: string, unit: "day" | "month", bars: number) {
  const date = parse(start);
  if (unit === "month") {
    const name = capital(shortMonth.format(date).replace(".", ""));
    return name.length > 4 ? name.slice(0, 4) : name;
  }
  if (bars <= 7) return capital(shortWeekday.format(date));
  const day = date.getUTCDate();
  return day === 1 || day % 5 === 0 ? String(day) : "";
}

/** "Lundi 7 décembre" or "Décembre 2026" */
export function barName(start: string, unit: "day" | "month"): string {
  const date = parse(start);
  const month = longMonth.format(date);
  return capital(
    unit === "month"
      ? `${month} ${date.getUTCFullYear()}`
      : `${longWeekday.format(date)} ${dayNumber(date)} ${month}`,
  );
}

/** The first letters of the first two words, or the first two letters. */
export function initials(title: string): string {
  const words = title.match(/[\p{L}\p{N}]+/gu) ?? [];
  const [first = "?", second] = words;
  const letters = second
    ? [...first].slice(0, 1).concat([...second].slice(0, 1))
    : [...first].slice(0, 2);
  return letters.join("").toLocaleUpperCase("fr-FR");
}

const dateTime = new Intl.DateTimeFormat("fr-FR", {
  weekday: "short",
  day: "numeric",
  month: "short",
  hour: "2-digit",
  minute: "2-digit",
});
const time = new Intl.DateTimeFormat("fr-FR", { timeStyle: "short" });

export const formatDateTime = (utcMs: number) => dateTime.format(utcMs);
export const formatTime = (utcMs: number) => time.format(utcMs);

export function nameFromPath(path: string): string {
  const file = path.split(/[\\/]/).at(-1) ?? "";
  return file.replace(/\.exe$/i, "");
}
