import { vi } from './vi';

export type MessageKey = keyof typeof vi;
// Add another catalog with the same keys to support a new locale.
const catalog: Record<MessageKey, string> = vi;

export const t = (
  key: MessageKey,
  values: Record<string, string | number> = {},
) =>
  catalog[key].replace(/\{(\w+)\}/g, (_, name: string) =>
    String(values[name] ?? ''),
  );

export const WEEKDAYS = ['T2', 'T3', 'T4', 'T5', 'T6', 'T7', 'CN'];
export const WEEKDAYS_LONG = [
  'Thứ Hai',
  'Thứ Ba',
  'Thứ Tư',
  'Thứ Năm',
  'Thứ Sáu',
  'Thứ Bảy',
  'Chủ Nhật',
];
