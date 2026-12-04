// Civil dates are 'YYYY-MM-DD' strings; arithmetic goes through UTC so the
// browser zone never leaks in. Zone conversion uses Intl only.
export type ISODate = string;

const pad = (n: number) => String(n).padStart(2, '0');
export const DAY_MS = 86_400_000;

export const toUTC = (d: ISODate) => Date.parse(`${d}T00:00:00Z`);
export const fromUTC = (ms: number): ISODate =>
  new Date(ms).toISOString().slice(0, 10);
export const addDays = (d: ISODate, n: number) =>
  fromUTC(toUTC(d) + n * DAY_MS);
export const diffDays = (a: ISODate, b: ISODate) =>
  Math.round((toUTC(a) - toUTC(b)) / DAY_MS);
export const ymd = (y: number, m: number, d: number) =>
  fromUTC(Date.UTC(y, m - 1, d));
export const parts = (d: ISODate) => {
  const [y, m, day] = d.split('-').map(Number);
  return { y: y!, m: m!, d: day! };
};
/** ISO weekday, 1 = Monday. */
export const weekday = (d: ISODate) => new Date(toUTC(d)).getUTCDay() || 7;
export const startOfWeek = (d: ISODate) => addDays(d, 1 - weekday(d));
export const startOfMonth = (d: ISODate) => `${d.slice(0, 7)}-01`;
export const addMonths = (d: ISODate, n: number) => {
  const { y, m, d: day } = parts(d);
  const last = new Date(Date.UTC(y, m - 1 + n + 1, 0)).getUTCDate();
  return ymd(y, m + n, Math.min(day, last));
};
export const range = (start: ISODate, count: number) =>
  Array.from({ length: count }, (_, i) => addDays(start, i));
/** Six Monday-first weeks covering the month of `d`. */
export const monthGrid = (d: ISODate) =>
  range(startOfWeek(startOfMonth(d)), 42);

export const formatDate = (d: ISODate) => {
  const p = parts(d);
  return `${pad(p.d)}/${pad(p.m)}/${p.y}`;
};
/** Accepts d/m/yyyy; returns null for impossible dates. */
export const parseDate = (text: string): ISODate | null => {
  const m = /^\s*(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})\s*$/.exec(text);
  if (!m) return null;
  const [d, mo, y] = [Number(m[1]), Number(m[2]), Number(m[3])];
  const iso = ymd(y, mo, d);
  const p = parts(iso);
  return p.d === d && p.m === mo && p.y === y ? iso : null;
};
export const formatTime = (minutes: number) =>
  `${pad(Math.floor(minutes / 60) % 24)}:${pad(minutes % 60)}`;
/** Normalises '9:30', '0930' or '9h30' to 'HH:mm'; null if impossible. */
export const normalizeTime = (text: string) => {
  const m = /^\s*(\d{1,2})(?:[:h.]?(\d{2}))?\s*$/.exec(text);
  const [h, min] = [Number(m?.[1]), Number(m?.[2] ?? 0)];
  return m && h < 24 && min < 60 ? formatTime(h * 60 + min) : null;
};
export const parseTime = (text: string) => {
  const [h, m] = text.split(':').map(Number);
  return (h ?? 0) * 60 + (m ?? 0);
};

const formatters = new Map<string, Intl.DateTimeFormat>();
function formatter(timeZone: string) {
  let f = formatters.get(timeZone);
  if (!f) {
    f = new Intl.DateTimeFormat('en-CA', {
      timeZone,
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
      hourCycle: 'h23',
    });
    formatters.set(timeZone, f);
  }
  return f;
}

/** Wall clock in a zone, expressed as "UTC milliseconds" for arithmetic. */
export function wallMs(instant: number, timeZone: string) {
  const p: Record<string, number> = {};
  for (const part of formatter(timeZone).formatToParts(instant))
    p[part.type] = Number(part.value);
  return Date.UTC(p.year!, p.month! - 1, p.day, p.hour, p.minute, p.second);
}

export function zoned(instant: string | number, timeZone: string) {
  const wall = wallMs(
    typeof instant === 'string' ? Date.parse(instant) : instant,
    timeZone,
  );
  const date = fromUTC(wall);
  return { date, minutes: Math.round((wall - toUTC(date)) / 60_000) };
}

/** Instant for a wall time. A DST gap resolves forward. */
export function instantFromWall(wall: number, timeZone: string) {
  const offset = (t: number) => wallMs(t, timeZone) - t;
  const first = wall - offset(wall);
  const second = wall - offset(first);
  if (wallMs(first, timeZone) === wall) return first;
  if (wallMs(second, timeZone) === wall) return second;
  return Math.max(first, second);
}

export const instantAt = (d: ISODate, minutes: number, timeZone: string) =>
  instantFromWall(toUTC(d) + minutes * 60_000, timeZone);

/** RFC 3339 string carrying the zone's offset. */
export function isoInZone(instant: number, timeZone: string) {
  const wall = wallMs(instant, timeZone);
  const off = Math.round((wall - instant) / 60_000);
  const abs = Math.abs(off);
  return `${new Date(wall).toISOString().slice(0, 19)}${off < 0 ? '-' : '+'}${pad(Math.floor(abs / 60))}:${pad(abs % 60)}`;
}
