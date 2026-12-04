import type { components } from '@vietcalendar/shared';

type S = components['schemas'];
export type User = S['User'];
export type Settings = S['Settings'];
export type Calendar = S['Calendar'];
export type CalendarInput = S['CalendarInput'];
export type Grant = S['Grant'];
export type EventData = S['Event'];
export type EventInput = S['EventInput'];
export type Occurrence = S['Occurrence'];
export type When = S['When'];
export type Timed = S['Timed'];
export type AllDay = S['AllDay'];
export type Repeat = S['Repeat'];
export type LunarRule = S['LunarRule'];
export type Reminder = S['Reminder'];
export type Day = S['Day'];
export type Adjustment = S['Adjustment'];
export type Group = S['Group'];
export type Scope = 'this' | 'following' | 'all';

export const isAllDay = (w: When): w is AllDay => 'startDate' in w;
export const isLunar = (r: Repeat | undefined): r is LunarRule =>
  !!r && 'frequency' in r;
export const canEdit = (c: Calendar | undefined) =>
  c?.effectiveRole === 'edit' || c?.effectiveRole === 'manage';
