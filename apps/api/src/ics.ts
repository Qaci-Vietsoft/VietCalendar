import {
  bounds,
  fromLocalStamp,
  instanceKey,
  instances,
  localDate,
  localStamp,
  validateEvent,
} from '@vietcalendar/shared/time';
import { escapeText, folded, stamp } from './mail.js';
import { error, type DB, type S } from './store.js';

type Event = S['EventInput'];
const KINDS = ['event', 'focus', 'outOfOffice'];
const LUNAR = 'X-VIETCALENDAR-LUNAR';
const HOUR = 3600000;

// ---------------------------------------------------------------- export

const compactDate = (date: string) => date.replaceAll('-', '');
/** A DTSTART-style property for an instant (or date) in the series zone. */
function timeProp(name: string, value: number | string, zone: string) {
  if (typeof value === 'string')
    return `${name};VALUE=DATE:${compactDate(value)}`;
  if (zone === 'UTC') return `${name}:${stamp(new Date(value).toISOString())}`;
  return `${name};TZID=${zone}:${localStamp(value, zone)}`;
}
function keyValue(key: string): number | string {
  return key.includes('T') ? Date.parse(key) : key;
}
/** Event properties, with VALARM blocks separate so they can close the VEVENT. */
function describe(e: Event) {
  const w = e.when;
  const props =
    'start' in w
      ? [
          timeProp('DTSTART', Date.parse(w.start), w.timezone),
          timeProp('DTEND', Date.parse(w.end), w.timezone),
        ]
      : [
          timeProp('DTSTART', w.startDate, w.timezone),
          timeProp('DTEND', w.endDate, w.timezone),
          'X-VIETCALENDAR-TZID:' + w.timezone,
        ];
  for (const [field, value] of [
    ['SUMMARY', e.title],
    ['LOCATION', e.location],
    ['DESCRIPTION', e.description],
  ])
    if (value) props.push(field + ':' + escapeText(value));
  props.push('TRANSP:' + (e.busy ? 'OPAQUE' : 'TRANSPARENT'));
  if (e.kind !== 'event') props.push('X-VIETCALENDAR-KIND:' + e.kind);
  const alarms = e.reminders.flatMap((r) => [
    'BEGIN:VALARM',
    'ACTION:' + (r.channel === 'email' ? 'EMAIL' : 'DISPLAY'),
    `TRIGGER:-PT${r.minutesBefore}M`,
    'DESCRIPTION:' + escapeText(e.title),
    'END:VALARM',
  ]);
  return { props, alarms };
}
/** Recurrence properties of a series, ending a split series before its stop key. */
function recurrence(body: Event, stopKey: string | null) {
  const repeat = body.repeat,
    zone = body.when.timezone;
  if (!repeat) return [];
  if ('rrule' in repeat) {
    if (!stopKey) return ['RRULE:' + repeat.rrule];
    let count = 0;
    instances(body, Date.parse('9999-12-31'), (when) => {
      if (instanceKey(when) >= stopKey) return false;
      count++;
    });
    const rule = repeat.rrule
      .split(';')
      .filter((part) => !/^(COUNT|UNTIL)=/.test(part));
    return ['RRULE:' + [...rule, 'COUNT=' + count].join(';')];
  }
  const rule = { ...repeat };
  if (stopKey) {
    const day = stopKey.includes('T')
      ? localDate(Date.parse(stopKey), zone)
      : stopKey;
    const until = new Date(Date.parse(day) - 86400000)
      .toISOString()
      .slice(0, 10);
    if (!rule.until || rule.until > until) rule.until = until;
  }
  return [`${LUNAR};X-VERSION=1:` + escapeText(JSON.stringify(rule))];
}
export async function exportCalendar(db: DB, calendarId: string) {
  const now = stamp(new Date().toISOString());
  const out = [
    'BEGIN:VCALENDAR',
    'VERSION:2.0',
    'PRODID:-//VietCalendar//EN',
    'CALSCALE:GREGORIAN',
  ];
  const rows = (
    await db.query<{
      id: string;
      uid: string;
      sequence: number;
      body: Event;
      stop_key: string | null;
    }>(
      'SELECT id,uid,sequence,body,stop_key FROM event WHERE calendar_id=$1 ORDER BY uid',
      [calendarId],
    )
  ).rows;
  for (const row of rows) {
    const zone = row.body.when.timezone;
    const exceptions = (
      await db.query<{ instance_key: string; replacement: Event | null }>(
        'SELECT instance_key,replacement FROM event_exception WHERE event_id=$1 ORDER BY instance_key',
        [row.id],
      )
    ).rows.filter((x) => !row.stop_key || x.instance_key < row.stop_key);
    const head = [
      'UID:' + escapeText(row.uid),
      'DTSTAMP:' + now,
      'SEQUENCE:' + row.sequence,
    ];
    const master = describe(row.body);
    out.push(
      'BEGIN:VEVENT',
      ...head,
      ...master.props,
      ...recurrence(row.body, row.stop_key),
      ...exceptions
        .filter((x) => !x.replacement)
        .map((x) => timeProp('EXDATE', keyValue(x.instance_key), zone)),
      ...master.alarms,
      'END:VEVENT',
    );
    for (const x of exceptions) {
      if (!x.replacement) continue;
      const part = describe(x.replacement);
      out.push(
        'BEGIN:VEVENT',
        ...head,
        timeProp('RECURRENCE-ID', keyValue(x.instance_key), zone),
        ...part.props,
        ...part.alarms,
        'END:VEVENT',
      );
    }
  }
  out.push('END:VCALENDAR', '');
  return out.map(folded).join('\r\n');
}

// ---------------------------------------------------------------- import

interface Prop {
  name: string;
  params: Record<string, string>;
  value: string;
}
interface Component {
  props: Prop[];
  alarms: Prop[][];
}
const unescapeText = (v: string) =>
  v.replace(/\\([\\;,nN])/g, (_, c) => (c === 'n' || c === 'N' ? '\n' : c));
function parseLine(line: string): Prop {
  let i = 0,
    quoted = false;
  for (; i < line.length; i++) {
    if (line[i] === '"') quoted = !quoted;
    else if (line[i] === ':' && !quoted) break;
  }
  if (i === line.length) error(422, 'Malformed line: ' + line.slice(0, 40));
  const [name, ...rest] = line.slice(0, i).split(';');
  const params: Record<string, string> = {};
  for (const p of rest) {
    const eq = p.indexOf('=');
    if (eq > 0)
      params[p.slice(0, eq).toUpperCase()] = p
        .slice(eq + 1)
        .replace(/^"|"$/g, '');
  }
  return { name: name.toUpperCase(), params, value: line.slice(i + 1) };
}
function parse(text: string) {
  const lines = text
    .replace(/\r?\n[ \t]/g, '')
    .split(/\r?\n/)
    .filter((l) => l.trim());
  if (lines[0]?.trim().toUpperCase() !== 'BEGIN:VCALENDAR')
    error(422, 'Not an iCalendar file');
  const events: Component[] = [];
  const stack: string[] = [];
  let current: Component | undefined, alarm: Prop[] | undefined;
  for (const line of lines) {
    const p = parseLine(line);
    if (p.name === 'BEGIN') {
      const kind = p.value.toUpperCase();
      stack.push(kind);
      if (kind === 'VEVENT') events.push((current = { props: [], alarms: [] }));
      else if (kind === 'VALARM' && current) current.alarms.push((alarm = []));
      continue;
    }
    if (p.name === 'END') {
      const kind = stack.pop();
      if (kind !== p.value.toUpperCase()) error(422, 'Unbalanced ' + p.value);
      if (kind === 'VEVENT') current = undefined;
      if (kind === 'VALARM') alarm = undefined;
      continue;
    }
    if (alarm) alarm.push(p);
    else if (current && stack.at(-1) === 'VEVENT') current.props.push(p);
  }
  if (stack.length) error(422, 'Unterminated ' + stack.at(-1));
  return events;
}
function checkZone(zone: string) {
  try {
    new Intl.DateTimeFormat('en', { timeZone: zone });
  } catch {
    error(422, 'Unsupported time zone ' + zone);
  }
  return zone;
}
/** Read a DATE or DATE-TIME value; dates return ISO strings, times epoch ms. */
function readTime(p: Prop, fallbackZone: string, value = p.value) {
  if (p.params.VALUE === 'DATE' || /^\d{8}$/.test(value)) {
    const m = /^(\d{4})(\d{2})(\d{2})$/.exec(value);
    if (!m) error(422, 'Invalid date ' + value);
    return { date: `${m[1]}-${m[2]}-${m[3]}`, zone: fallbackZone };
  }
  const m = /^(\d{8}T\d{6})(Z?)$/.exec(value);
  if (!m) error(422, 'Invalid date-time ' + value);
  if (m[2]) {
    const [, y, mo, d, h, mi, s] =
      /^(\d{4})(\d{2})(\d{2})T(\d{2})(\d{2})(\d{2})$/.exec(m[1])!;
    return { ms: Date.UTC(+y, +mo - 1, +d, +h, +mi, +s), zone: 'UTC' };
  }
  const zone = checkZone(p.params.TZID ?? fallbackZone);
  return { ms: fromLocalStamp(m[1], zone), zone };
}
function duration(text: string) {
  const m =
    /^([+-])?P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$/.exec(
      text,
    );
  if (!m || text.endsWith('P') || text.endsWith('T'))
    error(422, 'Invalid duration ' + text);
  const [, sign, w, d, h, mi, s] = m.map((x) => (x === undefined ? 0 : x));
  const ms = ((+w * 7 + +d) * 24 * 3600 + +h * 3600 + +mi * 60 + +s) * 1000;
  return sign === '-' ? -ms : ms;
}
function keyOf(p: Prop, zone: string, value?: string) {
  const t = readTime(p, zone, value);
  return t.date ?? new Date(t.ms!).toISOString();
}
function build(
  c: Component,
  calendarId: string,
  fallbackZone: string,
  base?: Event,
): Event {
  const one = (name: string) => c.props.find((p) => p.name === name);
  const text = (name: string) => {
    const p = one(name);
    return p ? unescapeText(p.value) : undefined;
  };
  const dtstart = one('DTSTART');
  if (!dtstart) error(422, 'Missing DTSTART');
  const floatingZone =
    one('X-VIETCALENDAR-TZID')?.value ?? base?.when.timezone ?? fallbackZone;
  const start = readTime(dtstart, checkZone(floatingZone));
  const dtend = one('DTEND'),
    dur = one('DURATION');
  let when: S['When'];
  if (start.date) {
    let endDate: string;
    if (dtend)
      endDate =
        readTime(dtend, start.zone).date ?? error(422, 'DTEND must be a date');
    else
      endDate = new Date(
        Date.parse(start.date) + (dur ? duration(dur.value) : 86400000),
      )
        .toISOString()
        .slice(0, 10);
    when = { startDate: start.date, endDate, timezone: start.zone };
  } else {
    const end = dtend
      ? (readTime(dtend, start.zone).ms ??
        error(422, 'DTEND must be a date-time'))
      : start.ms! + (dur ? duration(dur.value) : HOUR);
    when = {
      start: new Date(start.ms!).toISOString(),
      end: new Date(end).toISOString(),
      timezone: start.zone,
    };
  }
  const reminders: S['Reminder'][] = [];
  for (const a of c.alarms) {
    const trigger = a.find((p) => p.name === 'TRIGGER');
    const action = a.find((p) => p.name === 'ACTION')?.value.toUpperCase();
    if (
      !trigger ||
      trigger.params.VALUE === 'DATE-TIME' ||
      trigger.params.RELATED === 'END'
    )
      continue;
    const minutes = Math.round(-duration(trigger.value) / 60000);
    const channel = action === 'EMAIL' ? 'email' : 'inApp';
    if (
      minutes >= 0 &&
      !reminders.some(
        (r) => r.channel === channel && r.minutesBefore === minutes,
      )
    )
      reminders.push({ channel, minutesBefore: minutes });
  }
  const kind = one('X-VIETCALENDAR-KIND')?.value;
  const event: Event = {
    calendarId,
    title: text('SUMMARY') ?? base?.title ?? '',
    when,
    kind: (KINDS.includes(kind ?? '')
      ? kind
      : (base?.kind ?? 'event')) as Event['kind'],
    busy: one('TRANSP')
      ? one('TRANSP')!.value.toUpperCase() !== 'TRANSPARENT'
      : (base?.busy ?? true),
    guests: [],
    resourceIds: [],
    reminders: c.alarms.length || !base ? reminders : base.reminders,
  };
  const description = text('DESCRIPTION') ?? base?.description,
    location = text('LOCATION') ?? base?.location;
  if (description) event.description = description;
  if (location) event.location = location;
  if (!base) {
    const lunar = one(LUNAR),
      rrule = one('RRULE');
    if (lunar) {
      let rule: S['LunarRule'];
      try {
        const raw = JSON.parse(unescapeText(lunar.value));
        rule = {
          frequency: raw.frequency,
          day: raw.day,
          leapMonth: raw.leapMonth,
        };
        if (raw.month !== undefined) rule.month = raw.month;
        if (raw.until !== undefined) rule.until = raw.until;
      } catch {
        error(422, 'Invalid lunar rule');
      }
      if (
        !['monthly', 'yearly'].includes(rule!.frequency) ||
        !['regular', 'leap', 'both'].includes(rule!.leapMonth) ||
        !Number.isInteger(rule!.day) ||
        rule!.day < 1 ||
        rule!.day > 30 ||
        (rule!.month !== undefined &&
          !(
            Number.isInteger(rule!.month) &&
            rule!.month >= 1 &&
            rule!.month <= 12
          )) ||
        (rule!.until !== undefined && !/^\d{4}-\d{2}-\d{2}$/.test(rule!.until))
      )
        error(422, 'Invalid lunar rule');
      event.repeat = rule!;
    } else if (rrule)
      event.repeat = { rrule: rrule.value.replace(/^RRULE:/i, '') };
  }
  if (!event.title.trim()) event.title = '(không tiêu đề)';
  return event;
}
export async function importCalendar(
  db: DB,
  user: string,
  calendarId: string,
  text: string,
  fallbackZone: string,
) {
  if (typeof text !== 'string') error(422, 'Expected text/calendar');
  const groups = new Map<
    string,
    { master?: Component; overrides: Component[] }
  >();
  for (const c of parse(text)) {
    for (const name of ['RDATE', 'EXRULE'])
      if (c.props.some((p) => p.name === name))
        error(
          422,
          `Unsupported ${name} in ${c.props.find((p) => p.name === 'UID')?.value ?? 'event'}`,
        );
    if (c.props.filter((p) => p.name === 'RRULE').length > 1)
      error(422, 'Unsupported multiple RRULE');
    const uid =
      c.props.find((p) => p.name === 'UID')?.value ?? crypto.randomUUID();
    const group = groups.get(uid) ?? { overrides: [] };
    groups.set(uid, group);
    if (c.props.some((p) => p.name === 'RECURRENCE-ID'))
      group.overrides.push(c);
    else if (group.master) error(422, 'Duplicate UID ' + uid);
    else group.master = c;
  }
  let created = 0,
    skipped = 0;
  for (const [uid, { master, overrides }] of groups) {
    const exists = (
      await db.query('SELECT 1 FROM event WHERE calendar_id=$1 AND uid=$2', [
        calendarId,
        uid,
      ])
    ).rowCount;
    if (exists) {
      skipped++;
      continue;
    }
    if (!master) error(422, 'Recurrence override without its series: ' + uid);
    try {
      const body = build(master, calendarId, fallbackZone);
      validateEvent(body);
      const zone = body.when.timezone;
      const exceptions = new Map<string, Event | null>();
      for (const p of master.props.filter((p) => p.name === 'EXDATE'))
        for (const v of p.value.split(','))
          exceptions.set(keyOf(p, zone, v), null);
      for (const o of overrides) {
        if (!body.repeat) error(422, 'Recurrence override on a single event');
        const rid = o.props.find((p) => p.name === 'RECURRENCE-ID')!;
        if (rid.params.RANGE) error(422, 'Unsupported RANGE on RECURRENCE-ID');
        const cancelled = o.props.some(
          (p) => p.name === 'STATUS' && p.value.toUpperCase() === 'CANCELLED',
        );
        const replacement = cancelled ? null : build(o, calendarId, zone, body);
        if (replacement) validateEvent(replacement);
        exceptions.set(keyOf(rid, zone), replacement);
      }
      if (exceptions.size) {
        const keys = new Set<string>();
        const last = [...exceptions.keys()].sort().at(-1)!;
        const limit =
          (last.includes('T')
            ? Date.parse(last)
            : bounds({ startDate: last, endDate: last, timezone: zone })[0]) +
          2 * 86400000;
        instances(body, limit, (when) => {
          keys.add(instanceKey(when));
        });
        for (const k of exceptions.keys())
          if (!keys.has(k))
            error(422, 'Exception does not match an occurrence: ' + k);
      }
      const id = (
        await db.query(
          'INSERT INTO event(calendar_id,organizer_id,body,uid) VALUES($1,$2,$3,$4) RETURNING id',
          [calendarId, user, body, uid],
        )
      ).rows[0].id;
      for (const [key, replacement] of exceptions)
        await db.query('INSERT INTO event_exception VALUES($1,$2,$3)', [
          id,
          key,
          replacement,
        ]);
      created++;
    } catch (e) {
      const err = e as Error & { statusCode?: number };
      if (err instanceof RangeError || err.statusCode === 422)
        error(422, `${uid}: ${err.message}`);
      throw e;
    }
  }
  return { created, skipped };
}
