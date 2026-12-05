import type { Day } from './types';

const CAN = [
  'Giáp',
  'Ất',
  'Bính',
  'Đinh',
  'Mậu',
  'Kỷ',
  'Canh',
  'Tân',
  'Nhâm',
  'Quý',
];
const CHI = [
  'Tý',
  'Sửu',
  'Dần',
  'Mão',
  'Thìn',
  'Tỵ',
  'Ngọ',
  'Mùi',
  'Thân',
  'Dậu',
  'Tuất',
  'Hợi',
];

export const canChiYear = (y: number) =>
  `${CAN[(y + 6) % 10]} ${CHI[(y + 8) % 12]}`;

export const isKeyDay = (d: Day) => d.lunarDay === 1 || d.lunarDay === 15;

/** Compact cell label: the month appears on mùng 1 and rằm. */
export const lunarShort = (d: Day) =>
  isKeyDay(d)
    ? `${d.lunarDay}/${d.lunarMonth}${d.leap ? 'N' : ''}`
    : String(d.lunarDay);

export const lunarLong = (d: Day) =>
  `${d.lunarDay} tháng ${d.lunarMonth}${d.leap ? ' nhuận' : ''} âm lịch`;

/** The first ten days of a lunar month are "mùng". */
export const lunarSpoken = (d: Day) =>
  d.lunarDay <= 10 ? `Mùng ${lunarLong(d)}` : lunarLong(d);
