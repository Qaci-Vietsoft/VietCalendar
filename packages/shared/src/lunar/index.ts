// Ephemerides: Astronomy Engine by Don Cross (MIT), distributed with its license.
import { SearchMoonPhase, Seasons, SunPosition } from 'astronomy-engine';
const DAY = 86400000,
  offset = 7 * 3600000;
const civil = (instant: number) => Math.floor((instant + offset) / DAY);
const iso = (n: number) => new Date(n * DAY).toISOString().slice(0, 10);
type Month = {
  start: number;
  end: number;
  lunarMonth: number;
  lunarYear: number;
  leap: boolean;
};
const cache = new Map<number, Month[]>();
function month11(year: number) {
  const solstice = Seasons(year).dec_solstice.date.getTime();
  return SearchMoonPhase(
    0,
    new Date((civil(solstice) + 1) * DAY - offset),
    -32,
  )!.date;
}
function months(year: number) {
  const cached = cache.get(year);
  if (cached) return cached;
  const last = civil(month11(year + 1).getTime());
  const starts: number[] = [];
  let moon = month11(year);
  while (civil(moon.getTime()) < last) {
    starts.push(civil(moon.getTime()));
    moon = SearchMoonPhase(0, new Date(moon.getTime() + DAY), 32)!.date;
  }
  starts.push(last);
  const sector = (n: number) =>
    Math.floor(SunPosition(new Date(n * DAY - offset)).elon / 30);
  let number = 11,
    ly = year,
    used = false;
  const result: Month[] = [];
  for (let i = 0; i < starts.length - 1; i++) {
    const leap =
      i > 0 &&
      starts.length === 14 &&
      !used &&
      sector(starts[i]) === sector(starts[i + 1]);
    if (leap) used = true;
    else if (i) {
      number = (number % 12) + 1;
      if (number === 1) ly++;
    }
    result.push({
      start: starts[i],
      end: starts[i + 1],
      lunarMonth: number,
      lunarYear: ly,
      leap,
    });
  }
  cache.set(year, result);
  return result;
}
export function solarToLunar(date: string) {
  const n = Date.parse(date) / DAY,
    year = Number(date.slice(0, 4));
  if (!Number.isInteger(n) || iso(n) !== date || year < 1900 || year > 2099)
    throw new RangeError('Unsupported Vietnamese civil date');
  const span = months(year - 1);
  const { start, lunarMonth, lunarYear, leap } = (
    n < span[span.length - 1].end ? span : months(year)
  ).find((m) => m.start <= n && n < m.end)!;
  return { lunarDay: n - start + 1, lunarMonth, lunarYear, leap };
}
export function lunarToSolar(
  year: number,
  month: number,
  day: number,
  leap = false,
) {
  if (!Number.isInteger(year) || year < 1899 || year > 2099) return null;
  const m = [...months(year - 1), ...months(year)].find(
    (m) => m.lunarYear === year && m.lunarMonth === month && m.leap === leap,
  );
  if (!m || !Number.isInteger(day) || day < 1 || m.start + day > m.end)
    return null;
  const date = iso(m.start + day - 1);
  return date >= '1900-01-01' && date < '2100' ? date : null;
}
const holidays: Record<string, string> = {
  '01-01': 'Tết Dương lịch',
  '04-30': 'Ngày Giải phóng miền Nam',
  '05-01': 'Ngày Quốc tế Lao động',
  '09-02': 'Quốc khánh',
};
const terms =
  'Xuân phân|Thanh minh|Cốc vũ|Lập hạ|Tiểu mãn|Mang chủng|Hạ chí|Tiểu thử|Đại thử|Lập thu|Xử thử|Bạch lộ|Thu phân|Hàn lộ|Sương giáng|Lập đông|Tiểu tuyết|Đại tuyết|Đông chí|Tiểu hàn|Đại hàn|Lập xuân|Vũ thủy|Kinh trập'.split(
    '|',
  );
const branches = 'Tý Sửu Dần Mão Thìn Tỵ Ngọ Mùi Thân Dậu Tuất Hợi'.split(' ');
const hourMasks = [
  '110100101100',
  '001101001011',
  '110011010010',
  '101100110100',
  '001011001101',
  '010010110011',
];
export function almanacDay(
  date: string,
  showTerms = false,
  showAuspicious = false,
) {
  const lunar = solarToLunar(date),
    { lunarMonth: m, lunarDay: d, leap } = lunar;
  const labels = [holidays[date.slice(5)]].filter(Boolean);
  if (!leap) {
    if (m === 1 && d <= 3) labels.push('Tết Nguyên đán');
    if (m === 3 && d === 10) labels.push('Giỗ Tổ Hùng Vương');
    if (m === 8 && d === 15) labels.push('Tết Trung thu');
  }
  const n = Date.parse(date) / DAY,
    branch = (n + 2440588 + 1) % 12;
  return {
    date,
    ...lunar,
    labels,
    ...(showTerms
      ? {
          solarTerm:
            terms[
              Math.floor(
                SunPosition(new Date((n + 1) * DAY - offset - 1)).elon / 15,
              )
            ],
        }
      : {}),
    ...(showAuspicious
      ? {
          auspiciousDay: [0, 1, 4, 7].includes(
            (branch - 2 * (m - 1) + 24) % 12,
          ),
          auspiciousHours: branches.filter(
            (_, i) => hourMasks[branch % 6][i] === '1',
          ),
        }
      : {}),
  };
}
