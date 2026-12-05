import { useState } from 'react';
import type { Api } from '../api/client';
import {
  addDays,
  diffDays,
  formatTime,
  instantAt,
  isoInZone,
  normalizeTime,
  parseTime,
  zoned,
} from '../lib/date';
import { isAllDay } from '../lib/types';
import type {
  Answer,
  Calendar,
  Day,
  EventData,
  EventInput,
  Reminder,
  Resource,
  Timed,
  User,
} from '../lib/types';
import { t } from '../i18n';
import { formatWhen } from '../lib/format';
import { GuestPicker } from './GuestPicker';
import { fromForm, toForm } from './repeat';
import type { Preset, RepeatForm } from './repeat';
import { MyReply, ProposeForm } from './Reply';
import { Responses } from './Responses';
import { RoomPicker } from './RoomPicker';
import { Scheduler } from './Scheduler';
import { Row } from './Row';
import { DateInput, Modal } from './ui';
import { useDirectory } from './useDirectory';

const VN = 'Asia/Ho_Chi_Minh';
export const TIMEZONES = [
  VN,
  'Asia/Bangkok',
  'Asia/Singapore',
  'Asia/Tokyo',
  'Asia/Seoul',
  'Australia/Sydney',
  'Europe/London',
  'Europe/Paris',
  'America/New_York',
  'America/Los_Angeles',
  'UTC',
];
const PRESETS: Preset[] = [
  'none',
  'daily',
  'weekly',
  'weekdays',
  'monthly',
  'yearly',
  'lunarMonthly',
  'lunarYearly',
  'custom',
];

export const toInput = (event: EventData): EventInput => {
  const { id: _id, ...input } = event;
  void _id;
  return input;
};

function fields(input: EventInput) {
  const { when } = input;
  if (isAllDay(when))
    return {
      allDay: true,
      timezone: when.timezone,
      startDate: when.startDate,
      endDate: addDays(when.endDate, -1),
      startTime: '09:00',
      endTime: '10:00',
    };
  const start = zoned(when.start, when.timezone);
  const end = zoned(when.end, when.timezone);
  return {
    allDay: false,
    timezone: when.timezone,
    startDate: start.date,
    endDate: end.date,
    startTime: formatTime(start.minutes),
    endTime: formatTime(end.minutes),
  };
}

export function EventEditor(props: {
  api: Api;
  user: User;
  /** The viewer's display zone. */
  timeZone: string;
  initial: EventInput;
  /** Set once the event is saved. */
  eventId?: string;
  calendars: Calendar[];
  resources: Resource[];
  /** What the stored event holds, when `initial` is an unsaved retry. */
  saved?: EventInput;
  /** Why the last save was refused. */
  saveError?: string;
  readOnly: boolean;
  /** Present when the viewer is a guest. */
  answer?: Answer;
  /** Opened to suggest another time. */
  proposing?: boolean;
  onReplied: () => void;
  /** Lunar date of a civil date, from the almanac. */
  lunarOf: (date: string) => Promise<Day | undefined>;
  onSave: (input: EventInput, repeatChanged: boolean) => void;
  onDelete: () => void;
  onClose: () => void;
}) {
  const { api, user, initial, readOnly } = props;
  const existing = !!props.eventId;
  const directory = useDirectory(api);
  const [scheduling, setScheduling] = useState(false);
  const [applied, setApplied] = useState(false);
  const invited =
    !!props.answer ||
    initial.guests.some(
      (g) => g.email.toLowerCase() === user.email.toLowerCase(),
    );
  const [form, setForm] = useState(() => ({
    ...fields(initial),
    title: initial.title,
    calendarId: initial.calendarId,
    kind: initial.kind,
    busy: initial.busy,
    location: initial.location ?? '',
    description: initial.description ?? '',
    reminders: initial.reminders,
    guests: initial.guests,
    resourceIds: initial.resourceIds,
  }));
  const [repeat, setRepeat] = useState<RepeatForm>(() =>
    toForm(initial.repeat),
  );
  const [repeatTouched, setRepeatTouched] = useState(false);
  const [error, setError] = useState(props.saveError ?? '');
  // Optional rows stay folded until they hold something or are asked for.
  const [rows, setRows] = useState(() => ({
    zone: initial.when.timezone !== props.timeZone,
    location: !!initial.location,
    description: !!initial.description,
    kind: initial.kind !== 'event' || !initial.busy,
  }));
  const set = (patch: Partial<typeof form>) =>
    setForm((f) => ({ ...f, ...patch }));
  const lunar =
    repeat.preset === 'lunarMonthly' || repeat.preset === 'lunarYearly';
  // Lunar timed events are defined in Vietnamese time.
  const timezone = lunar && !form.allDay ? VN : form.timezone;
  const zones = TIMEZONES.includes(form.timezone)
    ? TIMEZONES
    : [form.timezone, ...TIMEZONES];

  async function syncLunar(date: string) {
    const day = date && (await props.lunarOf(date));
    if (day)
      setRepeat((r) => ({ ...r, day: day.lunarDay, month: day.lunarMonth }));
  }
  const changeRepeat = (patch: Partial<RepeatForm>) => {
    setRepeat((r) => ({ ...r, ...patch }));
    setRepeatTouched(true);
    if (patch.preset?.startsWith('lunar')) void syncLunar(form.startDate);
  };
  const changeStart = (startDate: string) => {
    if (!startDate) return set({ startDate });
    // Keep the length when the start moves.
    const length =
      form.startDate && form.endDate
        ? diffDays(form.endDate, form.startDate)
        : 0;
    set({ startDate, endDate: addDays(startDate, length) });
    // New events follow the picked day; saved series are handled on save.
    if (lunar && !existing) void syncLunar(startDate);
  };

  function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!form.startDate || !form.endDate) return setError(t('event.badDate'));
    let when: EventInput['when'];
    if (form.allDay) {
      if (form.endDate < form.startDate) return setError(t('event.badRange'));
      when = {
        startDate: form.startDate,
        endDate: addDays(form.endDate, 1),
        timezone,
      };
    } else {
      const from = normalizeTime(form.startTime);
      const until = normalizeTime(form.endTime);
      if (!from || !until) return setError(t('event.badTime'));
      const start = instantAt(form.startDate, parseTime(from), timezone);
      const end = instantAt(form.endDate, parseTime(until), timezone);
      if (end <= start) return setError(t('event.badRange'));
      when = {
        start: isoInZone(start, timezone),
        end: isoInZone(end, timezone),
        timezone,
      };
    }
    const rule = repeatTouched ? fromForm(repeat, form.allDay) : initial.repeat;
    const { repeat: _old, ...base } = initial;
    void _old;
    props.onSave(
      {
        ...base,
        title: form.title.trim(),
        calendarId: form.calendarId,
        kind: form.kind,
        // The server always counts an absence as busy.
        busy: form.busy || form.kind === 'outOfOffice',
        location: form.location,
        description: form.description,
        reminders: form.reminders,
        guests: form.guests,
        resourceIds: form.resourceIds,
        when,
        ...(rule ? { repeat: rule } : {}),
      },
      JSON.stringify(rule) !== JSON.stringify(initial.repeat),
    );
  }

  const setReminder = (index: number, patch: Partial<Reminder>) =>
    set({
      reminders: form.reminders.map((r, i) =>
        i === index ? { ...r, ...patch } : r,
      ),
    });
  const writable = props.calendars.filter(
    (c) =>
      c.effectiveRole === 'edit' ||
      c.effectiveRole === 'manage' ||
      c.id === initial.calendarId,
  );

  /** Moves the form to a proposed or suggested time; Save still decides. */
  const useTime = (time: Timed) =>
    setForm((f) => ({
      ...f,
      // Shown in the zone the event already uses.
      ...fields({ ...initial, when: { ...time, timezone: f.timezone } }),
    }));
  /** The form's time, once it is complete and ordered. */
  const span = (): EventInput['when'] | undefined => {
    if (!form.startDate || !form.endDate) return undefined;
    if (form.allDay)
      return form.endDate < form.startDate
        ? undefined
        : {
            startDate: form.startDate,
            endDate: addDays(form.endDate, 1),
            timezone,
          };
    const from = normalizeTime(form.startTime);
    const until = normalizeTime(form.endTime);
    if (!from || !until) return undefined;
    const start = instantAt(form.startDate, parseTime(from), timezone);
    const end = instantAt(form.endDate, parseTime(until), timezone);
    return end > start
      ? {
          start: isoInZone(start, timezone),
          end: isoInZone(end, timezone),
          timezone,
        }
      : undefined;
  };
  const stored = props.saved ?? initial;
  const held = props.eventId
    ? {
        eventId: props.eventId,
        calendarId: stored.calendarId,
        ids: stored.resourceIds,
      }
    : undefined;
  const length = () => {
    const from = normalizeTime(form.startTime);
    const until = normalizeTime(form.endTime);
    if (form.allDay || !from || !until) return undefined;
    const minutes =
      diffDays(form.endDate, form.startDate) * 1440 +
      parseTime(until) -
      parseTime(from);
    return minutes > 0 && minutes <= 480 ? minutes : undefined;
  };

  return (
    <>
      <Modal
        title={t(
          readOnly ? 'event.view' : existing ? 'event.edit' : 'event.new',
        )}
        onClose={props.onClose}
        className="editor"
      >
        {invited && props.eventId && (
          <section className="field invitee">
            <h3>{initial.title || t('event.untitled')}</h3>
            <p className="muted">{formatWhen(initial.when, props.timeZone)}</p>
            <span>{t('reply.title')}</span>
            <MyReply
              api={api}
              eventId={props.eventId}
              fallback={props.answer}
              onReplied={props.onReplied}
            />
            <ProposeForm
              startOpen={props.proposing}
              when={initial.when}
              timeZone={props.timeZone}
              onSend={(proposal) => api.propose(props.eventId!, proposal)}
            />
          </section>
        )}
        <form
          onSubmit={submit}
          noValidate
          onKeyDown={(e) => {
            if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
              e.preventDefault();
              e.currentTarget.requestSubmit();
            }
          }}
        >
          {readOnly && !invited && (
            <p className="notice">{t('event.readOnly')}</p>
          )}
          <fieldset disabled={readOnly} className="plain">
            {!(invited && readOnly) && (
              <input
                className="title-input"
                aria-label={t('event.title')}
                placeholder={t('event.titlePlaceholder')}
                value={form.title}
                data-autofocus
                onChange={(e) => set({ title: e.target.value })}
              />
            )}
            <Row icon="clock">
              <label className="choice">
                <input
                  type="checkbox"
                  checked={form.allDay}
                  onChange={(e) => set({ allDay: e.target.checked })}
                />
                {t('event.allDay')}
              </label>
              <div className="pair">
                <DateInput
                  label={t('event.start')}
                  value={form.startDate}
                  onChange={changeStart}
                />
                {!form.allDay && (
                  <label className="field time">
                    <span>{t('event.time')}</span>
                    <input
                      inputMode="numeric"
                      placeholder="hh:mm"
                      aria-label={`${t('event.time')} ${t('event.start')}`}
                      aria-invalid={!normalizeTime(form.startTime)}
                      value={form.startTime}
                      onChange={(e) => set({ startTime: e.target.value })}
                      onBlur={() =>
                        set({
                          startTime:
                            normalizeTime(form.startTime) ?? form.startTime,
                        })
                      }
                    />
                  </label>
                )}
              </div>
              <div className="pair">
                <DateInput
                  label={t('event.end')}
                  value={form.endDate}
                  onChange={(endDate) => set({ endDate })}
                />
                {!form.allDay && (
                  <label className="field time">
                    <span>{t('event.time')}</span>
                    <input
                      inputMode="numeric"
                      placeholder="hh:mm"
                      aria-label={`${t('event.time')} ${t('event.end')}`}
                      aria-invalid={!normalizeTime(form.endTime)}
                      value={form.endTime}
                      onChange={(e) => set({ endTime: e.target.value })}
                      onBlur={() =>
                        set({
                          endTime: normalizeTime(form.endTime) ?? form.endTime,
                        })
                      }
                    />
                  </label>
                )}
              </div>
              {rows.zone && (
                <label className="field zone">
                  <span>{t('event.timezone')}</span>
                  <select
                    value={timezone}
                    disabled={lunar && !form.allDay}
                    onChange={(e) => set({ timezone: e.target.value })}
                  >
                    {zones.map((z) => (
                      <option key={z}>{z}</option>
                    ))}
                  </select>
                </label>
              )}
              <label className="field">
                <span>{t('repeat.title')}</span>
                <select
                  value={repeat.preset}
                  onChange={(e) =>
                    changeRepeat({ preset: e.target.value as Preset })
                  }
                >
                  {PRESETS.map((p) => (
                    <option key={p} value={p}>
                      {t(`repeat.${p}`)}
                    </option>
                  ))}
                </select>
              </label>
              {lunar && (
                <div className="sub lunar-box">
                  <div className="pair">
                    <label className="field">
                      <span>{t('repeat.lunarDay')}</span>
                      <input
                        type="number"
                        min={1}
                        max={30}
                        value={repeat.day}
                        onChange={(e) =>
                          changeRepeat({ day: Number(e.target.value) })
                        }
                      />
                    </label>
                    {repeat.preset === 'lunarYearly' && (
                      <label className="field">
                        <span>{t('repeat.lunarMonth')}</span>
                        <input
                          type="number"
                          min={1}
                          max={12}
                          value={repeat.month}
                          onChange={(e) =>
                            changeRepeat({ month: Number(e.target.value) })
                          }
                        />
                      </label>
                    )}
                    <label className="field">
                      <span>{t('repeat.leap')}</span>
                      <select
                        value={repeat.leapMonth}
                        onChange={(e) =>
                          changeRepeat({
                            leapMonth: e.target
                              .value as RepeatForm['leapMonth'],
                          })
                        }
                      >
                        {(['regular', 'leap', 'both'] as const).map((v) => (
                          <option key={v} value={v}>
                            {t(`repeat.leap.${v}`)}
                          </option>
                        ))}
                      </select>
                    </label>
                  </div>
                  <p className="muted">{t('repeat.lunarNote')}</p>
                </div>
              )}
              {repeat.preset === 'custom' && (
                <label className="field sub">
                  <span>{t('repeat.rrule')}</span>
                  <input
                    value={repeat.rrule}
                    onChange={(e) => changeRepeat({ rrule: e.target.value })}
                  />
                </label>
              )}
              {!['none', 'custom', 'weekdays'].includes(repeat.preset) && (
                <div className="pair sub">
                  {!lunar && (
                    <label className="field">
                      <span>{t('repeat.interval')}</span>
                      <input
                        type="number"
                        min={1}
                        value={repeat.interval}
                        onChange={(e) =>
                          changeRepeat({ interval: Number(e.target.value) })
                        }
                      />
                    </label>
                  )}
                  <DateInput
                    label={t('repeat.until')}
                    value={repeat.until}
                    onChange={(until) => changeRepeat({ until })}
                  />
                </div>
              )}
            </Row>

            <Row icon="people">
              <GuestPicker
                label={t('guest.title')}
                placeholder={t('guest.placeholder')}
                value={form.guests}
                onChange={(guests) => set({ guests })}
                directory={directory}
                ownEmail={user.email}
                allowEmail
                disabled={readOnly}
              />
              {!readOnly && (
                <button
                  type="button"
                  className="ghost small start"
                  onClick={() => setScheduling(true)}
                >
                  {t('schedule.title')}
                </button>
              )}
            </Row>
            {(rows.location ||
              props.resources.length > 0 ||
              form.resourceIds.length > 0) && (
              <Row icon="pin">
                {rows.location && (
                  <label className="field">
                    <span>{t('event.location')}</span>
                    <input
                      value={form.location}
                      onChange={(e) => set({ location: e.target.value })}
                    />
                  </label>
                )}
                {(props.resources.length > 0 ||
                  form.resourceIds.length > 0) && (
                  <RoomPicker
                    api={api}
                    resources={props.resources}
                    value={form.resourceIds}
                    onChange={(resourceIds) => {
                      setError('');
                      set({ resourceIds });
                    }}
                    when={span()}
                    repeat={
                      repeatTouched
                        ? fromForm(repeat, form.allDay)
                        : initial.repeat
                    }
                    held={held}
                    disabled={readOnly}
                  />
                )}
              </Row>
            )}
            {rows.description && (
              <Row icon="text">
                <label className="field">
                  <span>{t('event.description')}</span>
                  <textarea
                    rows={3}
                    value={form.description}
                    onChange={(e) => set({ description: e.target.value })}
                  />
                </label>
              </Row>
            )}
            <Row
              icon={{
                color:
                  props.calendars.find((c) => c.id === form.calendarId)
                    ?.color ?? 'var(--jade)',
              }}
            >
              {writable.some((c) => c.id === form.calendarId) && (
                <label className="field">
                  <span>{t('event.calendar')}</span>
                  <select
                    value={form.calendarId}
                    onChange={(e) => set({ calendarId: e.target.value })}
                  >
                    {writable.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.name}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              {rows.kind && (
                <div className="pair">
                  <label className="field">
                    <span>{t('event.kind')}</span>
                    <select
                      value={form.kind}
                      onChange={(e) =>
                        set({ kind: e.target.value as EventInput['kind'] })
                      }
                    >
                      {(['event', 'focus', 'outOfOffice'] as const).map((k) => (
                        <option key={k} value={k}>
                          {t(`event.kind.${k}`)}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="choice">
                    <input
                      type="checkbox"
                      checked={form.busy || form.kind === 'outOfOffice'}
                      disabled={form.kind === 'outOfOffice'}
                      onChange={(e) => set({ busy: e.target.checked })}
                    />
                    {t('event.busy')}
                  </label>
                </div>
              )}
            </Row>
            <Row icon="bell">
              <div className="field">
                <span>{t('reminder.title')}</span>
                {form.reminders.map((r, i) => (
                  <div className="reminder" key={i}>
                    <input
                      type="number"
                      min={0}
                      aria-label={t('reminder.minutes')}
                      value={r.minutesBefore}
                      onChange={(e) =>
                        setReminder(i, {
                          minutesBefore: Number(e.target.value),
                        })
                      }
                    />
                    <em>{t('reminder.before')}</em>
                    <select
                      aria-label={t('reminder.channel')}
                      value={r.channel}
                      onChange={(e) =>
                        setReminder(i, {
                          channel: e.target.value as Reminder['channel'],
                        })
                      }
                    >
                      <option value="inApp">{t('reminder.inApp')}</option>
                      <option value="email">{t('reminder.email')}</option>
                    </select>
                    <button
                      type="button"
                      className="icon-btn"
                      aria-label={t('reminder.remove')}
                      onClick={() =>
                        set({
                          reminders: form.reminders.filter((_, j) => j !== i),
                        })
                      }
                    >
                      ✕
                    </button>
                  </div>
                ))}
                <button
                  type="button"
                  className="ghost small"
                  onClick={() =>
                    set({
                      reminders: [
                        ...form.reminders,
                        { channel: 'inApp', minutesBefore: 10 },
                      ],
                    })
                  }
                >
                  + {t('reminder.add')}
                </button>
              </div>
            </Row>
            {!readOnly && (
              <div className="add-rows">
                {(
                  [
                    ['location', 'event.addLocation'],
                    ['description', 'event.addDescription'],
                    ['zone', 'event.addZone'],
                    ['kind', 'event.addKind'],
                  ] as const
                )
                  .filter(([key]) => !rows[key])
                  .map(([key, label]) => (
                    <button
                      type="button"
                      className="ghost small"
                      key={key}
                      onClick={() => setRows({ ...rows, [key]: true })}
                    >
                      + {t(label)}
                    </button>
                  ))}
              </div>
            )}
          </fieldset>
          {applied && (
            <p className="notice" role="status">
              {t('responses.applied')}
            </p>
          )}
          {!readOnly && props.eventId && initial.guests.length > 0 && (
            <Responses
              api={api}
              eventId={props.eventId}
              guests={initial.guests}
              when={initial.when}
              timeZone={props.timeZone}
              onApply={(proposal) => {
                useTime(proposal);
                setApplied(true);
              }}
            />
          )}
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
          {!readOnly && (
            <footer className="actions sticky">
              {existing && (
                <button
                  type="button"
                  className="danger"
                  onClick={props.onDelete}
                >
                  {t('event.delete')}
                </button>
              )}
              <button type="button" className="ghost" onClick={props.onClose}>
                {t('event.cancel')}
              </button>
              <button type="submit" className="primary">
                {t('event.save')}
              </button>
            </footer>
          )}
        </form>
      </Modal>
      {scheduling && (
        <Scheduler
          api={api}
          user={user}
          timeZone={props.timeZone}
          date={form.startDate || zoned(Date.now(), props.timeZone).date}
          guests={form.guests}
          duration={length()}
          onClose={() => setScheduling(false)}
          onPick={(slot, picked) => {
            setScheduling(false);
            // External guests cannot be compared, so keep them invited.
            const known = new Set(
              directory.people.map((p) => p.email.toLowerCase()),
            );
            set({
              guests: [
                ...picked,
                ...form.guests.filter(
                  (g) =>
                    !known.has(g.email.toLowerCase()) &&
                    !picked.some((p) => p.email === g.email),
                ),
              ],
            });
            useTime(slot);
          }}
        />
      )}
    </>
  );
}
