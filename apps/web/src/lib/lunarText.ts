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

/** Compact cell label: the month appears on mùng 1 so cells stay readable. */
export const lunarShort = (d: Day) =>
  d.lunarDay === 1
    ? `1/${d.lunarMonth}${d.leap ? 'N' : ''}`
    : String(d.lunarDay);

export const lunarLong = (d: Day) =>
  `${d.lunarDay} tháng ${d.lunarMonth}${d.leap ? ' nhuận' : ''} âm lịch`;
