// Editor form state <-> the contract's Repeat union.
import { isLunar } from '../lib/types';
import type { LunarRule, Repeat } from '../lib/types';

export type Preset =
  | 'none'
  | 'daily'
  | 'weekly'
  | 'weekdays'
  | 'monthly'
  | 'yearly'
  | 'lunarMonthly'
  | 'lunarYearly'
  | 'custom';

export interface RepeatForm {
  preset: Preset;
  interval: number;
  until: string;
  rrule: string;
  day: number;
  month: number;
  leapMonth: LunarRule['leapMonth'];
}

const WEEKDAYS_RULE = 'FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR';
const SIMPLE =
  /^FREQ=(DAILY|WEEKLY|MONTHLY|YEARLY)(?:;INTERVAL=(\d+))?(?:;UNTIL=(\d{4})(\d\d)(\d\d)(?:T\d{6}Z)?)?$/;

export function toForm(repeat: Repeat | undefined): RepeatForm {
  const form: RepeatForm = {
    preset: 'none',
    interval: 1,
    until: '',
    rrule: 'FREQ=WEEKLY;BYDAY=MO',
    day: 1,
    month: 1,
    leapMonth: 'regular',
  };
  if (!repeat) return form;
  if (isLunar(repeat))
    return {
      ...form,
      preset: repeat.frequency === 'monthly' ? 'lunarMonthly' : 'lunarYearly',
      day: repeat.day,
      month: repeat.month ?? 1,
      leapMonth: repeat.leapMonth,
      until: repeat.until ?? '',
    };
  const rrule = repeat.rrule;
  if (rrule === WEEKDAYS_RULE) return { ...form, preset: 'weekdays', rrule };
  const m = SIMPLE.exec(rrule);
  if (!m) return { ...form, preset: 'custom', rrule };
  return {
    ...form,
    rrule,
    preset: m[1]!.toLowerCase() as Preset,
    interval: Number(m[2] ?? 1),
    until: m[3] ? `${m[3]}-${m[4]}-${m[5]}` : '',
  };
}

export function fromForm(
  form: RepeatForm,
  allDay: boolean,
): Repeat | undefined {
  const { preset, until, interval } = form;
  if (preset === 'none') return undefined;
  if (preset === 'lunarMonthly' || preset === 'lunarYearly')
    return {
      frequency: preset === 'lunarMonthly' ? 'monthly' : 'yearly',
      day: form.day,
      ...(preset === 'lunarYearly' ? { month: form.month } : {}),
      leapMonth: form.leapMonth,
      ...(until ? { until } : {}),
    };
  if (preset === 'custom') return { rrule: form.rrule.trim() };
  if (preset === 'weekdays') return { rrule: WEEKDAYS_RULE };
  let rrule = `FREQ=${preset.toUpperCase()}`;
  if (interval > 1) rrule += `;INTERVAL=${interval}`;
  if (until)
    rrule += `;UNTIL=${until.replaceAll('-', '')}${allDay ? '' : 'T235959Z'}`;
  return { rrule };
}
