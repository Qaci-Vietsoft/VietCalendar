import type { components } from '@vietcalendar/shared';

type S = components['schemas'];
export type User = S['User'];
export type Settings = S['Settings'];
export type Calendar = S['Calendar'];
export type CalendarInput = S['CalendarInput'];
export type Grant = S['Grant'];
export type EventData = S['Event'];
export type EventInput = S['EventInput'];
/** `answer` marks an invitation in the viewer's own calendar. */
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
export type Task = S['Task'];
export type TaskInput = S['TaskInput'];
export type Notice = S['Notice'];
export type ImportResult = S['ImportResult'];
export type Department = S['Department'];
export type Resource = S['Resource'];
export type Contact = S['Contact'];
export type ContactInput = S['ContactInput'];
export type Schedule = S['Schedule'];
export type ScheduleInput = S['ScheduleInput'];
export type PublicSchedule = S['PublicSchedule'];
export type BookingInput = S['BookingInput'];
export type Booking = S['Booking'];
export type Guest = S['Guest'];
export type Attendee = S['Attendee'];
export type Answer = Attendee['answer'];
export type Reply = S['Response'];
export type Invitation = S['Invitation'];
export type AvailabilityInput = S['AvailabilityInput'];
export type Busy = S['Busy'];
export type Range = S['Range'];
export type WorkingWindow = S['Window'];
export type Scope = 'this' | 'following' | 'all';

export const isAllDay = (w: When): w is AllDay => 'startDate' in w;
export const isLunar = (r: Repeat | undefined): r is LunarRule =>
  !!r && 'frequency' in r;
export const canEdit = (c: Calendar | undefined) =>
  c?.effectiveRole === 'edit' || c?.effectiveRole === 'manage';
