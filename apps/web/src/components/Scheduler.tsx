import { useEffect, useState } from 'react';
import type { CSSProperties } from 'react';
import type { Api, ApiError } from '../api/client';
import { t } from '../i18n';
import {
  addDays,
  formatDate,
  formatTime,
  instantAt,
  isoInZone,
  zoned,
} from '../lib/date';
import { formatWhen } from '../lib/format';
import type { Busy, Guest, Range, Timed, User } from '../lib/types';
import { GuestPicker } from './GuestPicker';
import { DateInput, Modal } from './ui';
import { useDirectory } from './useDirectory';

const DURATIONS = [30, 45, 60, 90, 120];
const MAX_SLOTS = 8;

/** Minutes of `date` covered by a range, on the viewer's clock. */
function clip(range: Range, date: string, timeZone: string) {
  const start = zoned(range.start!, timeZone);
  const end = zoned(range.end!, timeZone);
  if (start.date > date || end.date < date) return;
  const from = start.date < date ? 0 : start.minutes;
  const to = end.date > date ? 1440 : end.minutes;
  return to > from ? { from, to } : undefined;
}

/** The server lists a 15-minute grid; show openings that do not overlap. */
function distinct(slots: Range[]) {
  const picked: Range[] = [];
  for (const slot of slots) {
    const last = picked.at(-1);
    if (!last || Date.parse(slot.start!) >= Date.parse(last.end!))
      picked.push(slot);
    if (picked.length === MAX_SLOTS) break;
  }
  return picked;
}

/** Colleagues' free/busy side by side, plus openings that fit everyone. */
export function Scheduler(props: {
  api: Api;
  user: User;
  timeZone: string;
  date: string;
  guests: Guest[];
  duration?: number;
  onPick: (slot: Timed, guests: Guest[]) => void;
  onClose: () => void;
}) {
  const { api, user, timeZone } = props;
  const directory = useDirectory(api);
  const [guests, setGuests] = useState(props.guests);
  const [date, setDate] = useState(props.date);
  const [shown, setShown] = useState(props.date);
  const pickDate = (next: string) => {
    setDate(next);
    if (next) setShown(next);
  };
  const [duration, setDuration] = useState(props.duration ?? 60);
  const [busy, setBusy] = useState<Busy[]>([]);
  /** People who do not share their busy times with the viewer. */
  const [hidden, setHidden] = useState<string[]>([]);
  const [loaded, setLoaded] = useState('');
  const [slots, setSlots] = useState<Range[] | null>(null);
  const [error, setError] = useState('');

  const colleagues: User[] = [];
  const external: string[] = [];
  for (const g of guests) {
    const person = directory.people.find(
      (p) => p.email.toLowerCase() === g.email.toLowerCase(),
    );
    if (person) colleagues.push(person);
    else external.push(g.email);
  }
  const people = [user, ...colleagues];
  const userIds = people.map((p) => p.id).join(',');
  const at = (d: string) => isoInZone(instantAt(d, 0, timeZone), timeZone);
  // The directory is needed to turn guest addresses into accounts.
  const ready = directory.people.length > 0 || directory.failed;

  const request = (from: string, days: number) => ({
    userIds: userIds.split(','),
    resourceIds: [],
    range: { start: at(from), end: at(addDays(from, days)) },
    durationMinutes: duration,
  });

  // One request per person: a single private calendar must not hide the rest.
  const key = `${userIds}|${shown}|${timeZone}`;
  useEffect(() => {
    if (!ready || !shown) return;
    let stale = false;
    setBusy([]);
    setError('');
    const ids = userIds.split(',');
    Promise.all(
      ids.map((id) =>
        api.availability({ ...request(shown, 1), userIds: [id] }).then(
          (list) => ({ id, list }),
          (e: ApiError) => {
            if (e.status === 403 || e.status === 404) return { id, list: null };
            throw e;
          },
        ),
      ),
    ).then(
      (results) => {
        if (stale) return;
        setBusy(results.flatMap((r) => r.list ?? []));
        setHidden(results.filter((r) => !r.list).map((r) => r.id));
        setLoaded(key);
      },
      (e: ApiError) => !stale && setError(e.message),
    );
    return () => {
      stale = true;
    };
  }, [api, ready, key]);

  const visible = userIds
    .split(',')
    .filter((id) => !hidden.includes(id))
    .join(',');
  // Suggestions wait until it is known whose calendars can be read.
  const checked = loaded === key;
  useEffect(() => {
    setSlots(null);
  }, [date, duration, userIds, timeZone]);
  useEffect(() => {
    if (!checked || !date || !visible) return;
    let stale = false;
    api.suggestions({ ...request(date, 7), userIds: visible.split(',') }).then(
      (list) => !stale && setSlots(distinct(list)),
      (e: ApiError) => !stale && setError(e.message),
    );
    return () => {
      stale = true;
    };
  }, [api, checked, date, duration, visible, timeZone]);

  const blocks = people.map((person) =>
    (busy.find((b) => b.subjectId === person.id)?.intervals ?? []).flatMap(
      (range) => clip(range, shown, timeZone) ?? [],
    ),
  );
  const all = blocks.flat();
  const first = Math.min(7, ...all.map((b) => Math.floor(b.from / 60)));
  const last = Math.max(19, ...all.map((b) => Math.ceil(b.to / 60)));
  const position = (from: number, to: number) =>
    ({
      top: `${((from / 60 - first) / (last - first)) * 100}%`,
      height: `${((to - from) / 60 / (last - first)) * 100}%`,
    }) as CSSProperties;
  const shownSlots =
    slots?.flatMap((slot) => clip(slot, shown, timeZone) ?? []) ?? [];

  return (
    <Modal title={t('schedule.title')} onClose={props.onClose} wide>
      <GuestPicker
        label={t('schedule.people')}
        placeholder={t('schedule.placeholder')}
        value={guests}
        onChange={setGuests}
        directory={directory}
        ownEmail={user.email}
        allowEmail={false}
      />
      <div className="pair">
        <DateInput
          label={t('schedule.date')}
          value={date}
          onChange={pickDate}
        />
        <label className="field">
          <span>{t('schedule.duration')}</span>
          <select
            value={duration}
            onChange={(e) => setDuration(Number(e.target.value))}
          >
            {[...new Set([...DURATIONS, duration])]
              .sort((a, b) => a - b)
              .map((m) => (
                <option key={m} value={m}>
                  {t('schedule.minutes', { count: m })}
                </option>
              ))}
          </select>
        </label>
      </div>
      {guests.length === 0 && <p className="muted">{t('schedule.pick')}</p>}
      {external.length > 0 && ready && (
        <p className="muted">
          {t('schedule.external', { emails: external.join(', ') })}
        </p>
      )}
      {hidden.length > 0 && (
        <p className="muted">
          {t('schedule.private', {
            names: people
              .filter((p) => hidden.includes(p.id))
              .map((p) => p.name)
              .join(', '),
          })}
        </p>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="day-switch">
        <button
          type="button"
          className="icon-btn"
          aria-label={t('schedule.prevDay')}
          onClick={() => setShown(addDays(shown, -1))}
        >
          ‹
        </button>
        <strong>{formatDate(shown)}</strong>
        <button
          type="button"
          className="icon-btn"
          aria-label={t('schedule.nextDay')}
          onClick={() => setShown(addDays(shown, 1))}
        >
          ›
        </button>
      </div>
      <div
        className="freebusy"
        role="group"
        aria-label={t('schedule.grid', { date: formatDate(shown) })}
        style={{ '--hours': last - first } as CSSProperties}
      >
        <div className="fb-hours" aria-hidden="true">
          <span />
          <div>
            {Array.from({ length: last - first }, (_, i) => (
              <small key={i}>{formatTime((first + i) * 60)}</small>
            ))}
          </div>
        </div>
        {people.map((person, i) => {
          const name = person.id === user.id ? t('schedule.me') : person.name;
          return (
            <div
              className={
                hidden.includes(person.id) ? 'fb-col fb-private' : 'fb-col'
              }
              key={person.id}
              data-person={person.email}
            >
              <span title={person.email}>{name}</span>
              <div>
                {shownSlots.map((s) => (
                  <i
                    key={s.from}
                    className="fb-free"
                    style={position(
                      Math.max(s.from, first * 60),
                      Math.min(s.to, last * 60),
                    )}
                  />
                ))}
                {blocks[i]!.map((b) => {
                  const label = t('schedule.busy', {
                    name,
                    from: formatTime(b.from),
                    to: formatTime(b.to),
                  });
                  return (
                    <i
                      key={`${b.from}-${b.to}`}
                      className="fb-busy"
                      role="img"
                      aria-label={label}
                      title={label}
                      style={position(
                        Math.max(b.from, first * 60),
                        Math.min(b.to, last * 60),
                      )}
                    />
                  );
                })}
              </div>
            </div>
          );
        })}
      </div>
      <p className="muted">{t('schedule.zone', { zone: timeZone })}</p>
      <section className="field">
        <span>{t('schedule.suggestions')}</span>
        {!slots && !error && <p className="muted">{t('state.loading')}</p>}
        {slots?.length === 0 && <p className="muted">{t('schedule.none')}</p>}
        <div className="slots">
          {slots?.map((slot) => {
            const timed = {
              start: isoInZone(Date.parse(slot.start!), timeZone),
              end: isoInZone(Date.parse(slot.end!), timeZone),
              timezone: timeZone,
            };
            return (
              <button
                type="button"
                className="ghost"
                key={slot.start}
                onClick={() => props.onPick(timed, guests)}
              >
                {formatWhen(timed, timeZone)}
              </button>
            );
          })}
        </div>
      </section>
    </Modal>
  );
}
