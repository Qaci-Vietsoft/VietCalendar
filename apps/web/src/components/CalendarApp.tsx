import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Api } from '../api/client';
import { ApiError } from '../api/client';
import { t, WEEKDAYS_LONG } from '../i18n';
import {
  addDays,
  addMonths,
  formatDate,
  formatTime,
  instantAt,
  isoInZone,
  monthGrid,
  parts,
  range,
  startOfMonth,
  startOfWeek,
  weekday,
  ymd,
  zoned,
} from '../lib/date';
import { canChiYear } from '../lib/lunarText';
import type { Connection } from '../lib/offline';
import { applyTheme } from '../lib/theme';
import { canEdit, isAllDay, isLunar } from '../lib/types';
import type {
  Calendar,
  Day,
  EventData,
  EventInput,
  Occurrence,
  Resource,
  Scope,
  Settings,
  User,
  When,
} from '../lib/types';
import { applyDelta, inputForScope, startDateOf } from '../lib/when';
import type { Delta } from '../lib/when';
import { AGENDA_DAYS, AgendaView } from '../views/AgendaView';
import { MonthView } from '../views/MonthView';
import { TimeGrid } from '../views/TimeGrid';
import { YearView } from '../views/YearView';
import { toItem } from '../views/model';
import type { Draft, Item, ViewProps } from '../views/model';
import { CalendarDialog } from './CalendarDialog';
import { ContactsPage } from './ContactsPage';
import { EventEditor, toInput } from './EventEditor';
import { IcsDialog } from './IcsDialog';
import { NoticesPanel } from './NoticesPanel';
import { SearchPanel } from './SearchPanel';
import { ShortcutHelp, useShortcuts } from './Shortcuts';
import type { Action } from './Shortcuts';
import { TasksPanel } from './TasksPanel';
import { useNotices } from './useNotices';
import { ScopeDialog } from './ScopeDialog';
import { Scheduler } from './Scheduler';
import { SchedulesPage } from './SchedulesPage';
import { SettingsDialog } from './SettingsDialog';
import { Sidebar } from './Sidebar';
import { MiniMonth } from '../views/MiniMonth';
import type { CreateKind } from './CreateMenu';
import { EventPopover } from './EventPopover';
import { Popover } from './Popover';
import type { Anchor } from './Popover';
import { QuickCreate } from './QuickCreate';

const VIEWS = ['day', 'week', 'month', 'year', 'agenda'] as const;
export type View = (typeof VIEWS)[number];
export type Page = 'calendar' | 'contacts' | 'schedules';

interface Change {
  eventId: string;
  instanceKey: string;
  before: When;
  edited: EventInput;
  repeatChanged: boolean;
  /** The stored event before a drag or arrow move, so it can be undone. */
  previous?: EventInput;
  /** Set when the editor made the change, to reopen it on a refusal. */
  editor?: Editing;
}

interface Editing {
  input: EventInput;
  /** Absent while creating. */
  target?: { eventId: string; instanceKey: string; before: When };
  readOnly: boolean;
  /** The viewer's answer when they are a guest. */
  answer?: Occurrence['answer'];
  saved?: EventInput;
  saveError?: string;
  proposing?: boolean;
  /** A retry keeps what the failed save had already decided. */
  retryScope?: Scope;
  repeatChanged?: boolean;
  /** A create that may or may not have reached the server. */
  attempt?: EventInput;
}

interface Peek {
  occ: Occurrence;
  anchor: Anchor;
  color: string;
  /** Loaded after the popover opens; never offline. */
  event?: EventData;
}

/** Calendars of other people stay off until chosen, per account and device. */
function storedOthers(userId: string): string[] {
  try {
    return JSON.parse(
      localStorage.getItem(`vietcalendar-others-${userId}`) ?? '[]',
    ) as string[];
  } catch {
    return [];
  }
}

/** A delete that waits out the undo window before it is sent. */
interface Held {
  id: number;
  title: string;
  undo: () => void;
  hides: (o: Occurrence) => boolean;
  timer: ReturnType<typeof setTimeout>;
  /** `leaving` sends at once: a closing page runs no later tasks. */
  send: (leaving?: boolean) => void;
}

const UNDO_MS = 6000;

interface Toast {
  text: string;
  undo?: () => void;
}

function storedView(): View {
  try {
    const saved = localStorage.getItem('vietcalendar-view') as View;
    if (VIEWS.includes(saved)) return saved;
  } catch {
    /* storage can be blocked */
  }
  return window.matchMedia?.('(max-width: 720px)').matches ? 'agenda' : 'week';
}

/** Resource calendars are opt-in, remembered per account on this device. */
function storedResources(userId: string): string[] {
  try {
    return JSON.parse(
      localStorage.getItem(`vietcalendar-resources-${userId}`) ?? '[]',
    ) as string[];
  } catch {
    return [];
  }
}

function viewRange(view: View, date: string): [string, string] {
  if (view === 'day') return [date, addDays(date, 1)];
  if (view === 'week') {
    const monday = startOfWeek(date);
    return [monday, addDays(monday, 7)];
  }
  if (view === 'month') {
    const grid = monthGrid(date);
    return [grid[0]!, addDays(grid[41]!, 1)];
  }
  if (view === 'agenda') return [date, addDays(date, AGENDA_DAYS)];
  const { y } = parts(date);
  return [ymd(y, 1, 1), ymd(y + 1, 1, 1)];
}

function step(view: View, date: string, direction: number) {
  if (view === 'day') return addDays(date, direction);
  if (view === 'week') return addDays(date, 7 * direction);
  if (view === 'agenda') return addDays(date, AGENDA_DAYS * direction);
  return addMonths(date, view === 'year' ? 12 * direction : direction);
}

/** The lunar months a view covers, e.g. "10–11". */
function lunarMonths(
  view: View,
  date: string,
  days: Map<string, Day>,
): string | undefined {
  if (view === 'year') return undefined;
  const [from, to] =
    view === 'month'
      ? [startOfMonth(date), addMonths(startOfMonth(date), 1)]
      : viewRange(view, date);
  const names = new Set<string>();
  for (let d = from; d < to; d = addDays(d, 1)) {
    const day = days.get(d);
    if (day) names.add(`${day.lunarMonth}${day.leap ? ' nhuận' : ''}`);
  }
  const list = [...names];
  if (!list.length) return undefined;
  return list.length > 1 ? `${list[0]}–${list.at(-1)}` : list[0];
}

function heading(view: View, date: string) {
  const { y, m } = parts(date);
  if (view === 'year') return `Năm ${y}`;
  if (view === 'month') return `Tháng ${m}, ${y}`;
  if (view === 'day')
    return `${WEEKDAYS_LONG[weekday(date) - 1]}, ${formatDate(date)}`;
  const [from, to] = viewRange(view, date);
  return `${formatDate(from).slice(0, 5)} – ${formatDate(addDays(to, -1))}`;
}

export function CalendarApp(props: {
  api: Api;
  user: User;
  connection: Connection;
  onLogout: () => void;
}) {
  const { api, user, connection } = props;
  const offline = connection.offline;
  const [settings, setSettings] = useState<Settings | null>(null);
  const [calendars, setCalendars] = useState<Calendar[]>([]);
  const [view, setViewState] = useState<View>(storedView);
  const [picked, setDate] = useState('');
  const [occurrences, setOccurrences] = useState<Occurrence[]>([]);
  const [days, setDays] = useState(new Map<string, Day>());
  const [version, setVersion] = useState(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState('');
  const [toast, setToastState] = useState<Toast | null>(null);
  const setToast = useCallback(
    (text: string, undo?: () => void) => setToastState({ text, undo }),
    [],
  );
  const [quick, setQuick] = useState<{
    draft: Draft;
    input: EventInput;
    anchor: Anchor;
  } | null>(null);
  const [peek, setPeek] = useState<Peek | null>(null);
  const [jump, setJump] = useState<{ anchor: Anchor; month: string } | null>(
    null,
  );
  const [removed, setRemoved] = useState<Held[]>([]);
  /** Deletes still inside their own undo windows, oldest first. */
  const held = useRef<Held[]>([]);
  /** Failed drafts waiting for the open editor to close. */
  const parked = useRef<Editing[]>([]);
  /** Where the last press landed, for popovers opened by it. */
  const pointer = useRef({ x: 0, y: 0 });
  const [drawer, setDrawer] = useState(false);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [scoping, setScoping] = useState<
    | { action: 'edit'; change: Change; scopes: Scope[] }
    | {
        action: 'delete';
        eventId: string;
        instanceKey: string;
        date: string;
        title: string;
      }
    | null
  >(null);
  const [calendarDialog, setCalendarDialog] = useState<{
    calendar: Calendar | null;
  } | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [scheduling, setScheduling] = useState(false);
  const [page, setPage] = useState<Page>('calendar');
  const [resources, setResources] = useState<Resource[]>([]);
  const [shownResources, setShownResources] = useState(() =>
    storedResources(user.id),
  );

  const [panel, setPanel] = useState<
    'search' | 'tasks' | 'notices' | 'ics' | 'keys' | null
  >(() => {
    const wanted = new URLSearchParams(window.location.search).get('do');
    return wanted === 'tasks' ? 'tasks' : null;
  });
  const [shownOthers, setShownOthers] = useState(() => storedOthers(user.id));
  const [people, setPeople] = useState<User[]>([]);
  const inbox = useNotices(api);
  const unread = inbox.notices.filter((n) => !n.read).length;

  const timezone = settings?.timezone ?? 'Asia/Ho_Chi_Minh';
  const today = zoned(Date.now(), timezone).date;
  const date = picked || today;
  const reload = useCallback(() => setVersion((v) => v + 1), []);
  const fail = useCallback(
    (e: unknown) => {
      if (e instanceof ApiError && e.status === 401) return props.onLogout();
      setError(e instanceof Error ? e.message : String(e));
    },
    [props],
  );
  const setView = (next: View) => {
    setViewState(next);
    try {
      localStorage.setItem('vietcalendar-view', next);
    } catch {
      /* storage can be blocked */
    }
  };

  /** What the server last confirmed, and the newest choice not yet sent. */
  const confirmed = useRef<Settings | null>(null);
  const unsent = useRef<Settings | null>(null);
  const writing = useRef(false);
  const loadSettings = () =>
    api.settings().then((loaded) => {
      confirmed.current = loaded;
      setSettings(loaded);
    }, fail);

  useEffect(() => {
    void loadSettings();
  }, [api]);

  useEffect(() => {
    // Without names the calendars keep their own.
    api.people().then(setPeople, () => undefined);
  }, [api]);

  useEffect(() => {
    if (editing || !parked.current.length) return;
    setEditing(parked.current.shift()!);
  }, [editing]);

  useEffect(() => {
    api.calendars().then(setCalendars, fail);
  }, [api, version]);

  useEffect(() => {
    api.resources().then(setResources, fail);
  }, [api]);

  const resourceCalendars = new Set(resources.map((r) => r.calendarId));
  /** Calendars people keep; a room's calendar only mirrors its bookings. */
  const own = calendars.filter((c) => !resourceCalendars.has(c.id));
  // Everyone's first calendar has the same name, so say whose it is.
  const personal = own.map((c) => {
    const owner =
      c.ownerId !== user.id && people.find((p) => p.id === c.ownerId)?.name;
    return owner && !c.name.includes(owner)
      ? { ...c, name: `${c.name} · ${owner}` }
      : c;
  });
  const others = own.filter((c) => c.ownerId !== user.id).map((c) => c.id);
  const hidden = [
    ...(settings?.hiddenCalendarIds ?? []).filter((id) => !others.includes(id)),
    ...others.filter((id) => !shownOthers.includes(id)),
  ];
  const toggleOther = (calendarId: string) => {
    const next = shownOthers.includes(calendarId)
      ? shownOthers.filter((x) => x !== calendarId)
      : [...shownOthers, calendarId];
    setShownOthers(next);
    try {
      localStorage.setItem(
        `vietcalendar-others-${user.id}`,
        JSON.stringify(next),
      );
    } catch {
      /* storage can be blocked */
    }
  };
  const toggleResource = (calendarId: string) => {
    const next = shownResources.includes(calendarId)
      ? shownResources.filter((x) => x !== calendarId)
      : [...shownResources, calendarId];
    setShownResources(next);
    try {
      localStorage.setItem(
        `vietcalendar-resources-${user.id}`,
        JSON.stringify(next),
      );
    } catch {
      /* storage can be blocked */
    }
  };

  const theme = settings?.theme;
  useEffect(() => {
    // Until the settings arrive the remembered theme stays.
    if (!theme) return;
    const media = window.matchMedia?.('(prefers-color-scheme: dark)');
    const apply = () => applyTheme(theme);
    apply();
    media?.addEventListener('change', apply);
    return () => media?.removeEventListener('change', apply);
  }, [theme]);

  // Fresh data as soon as the network returns.
  useEffect(() => {
    const online = () => {
      if (!settings) void loadSettings();
      setError('');
      reload();
      void inbox.reload();
    };
    window.addEventListener('online', online);
    // Reading again shows the saved copy and its age straight away.
    window.addEventListener('offline', reload);
    // The server can come back without the browser noticing any change.
    const retry = offline ? setInterval(online, 4000) : undefined;
    return () => {
      window.removeEventListener('online', online);
      window.removeEventListener('offline', reload);
      clearInterval(retry);
    };
  }, [api, settings, reload, offline]);

  const [from, to] = viewRange(view, date);
  const visibleIds = calendars
    .filter((c) =>
      resourceCalendars.has(c.id)
        ? shownResources.includes(c.id)
        : !hidden.includes(c.id),
    )
    .map((c) => c.id)
    .join(',');
  const almanacKey = `${settings?.showSolarTerms}${settings?.showAuspicious}`;

  useEffect(() => {
    if (!settings) return;
    let stale = false;
    const ids = visibleIds ? visibleIds.split(',') : [];
    const at = (d: string) => isoInZone(instantAt(d, 0, timezone), timezone);
    const request = ids.length
      ? api.occurrences(at(from), at(to), ids)
      : Promise.resolve([]);
    request.then(
      (list) => {
        if (stale) return;
        setOccurrences(list);
        setLoading(false);
      },
      (e) => {
        if (stale) return;
        // Offline with nothing saved for this range: show an empty calendar.
        if (e instanceof ApiError && e.status === 0) {
          setOccurrences([]);
          setLoading(false);
        }
        fail(e);
      },
    );
    return () => {
      stale = true;
    };
  }, [api, from, to, visibleIds, timezone, version, !settings]);

  // The almanac also covers the sidebar's mini month.
  const monthStart = startOfMonth(date);
  const monthEnd = addMonths(monthStart, 1);
  const lunarFrom = from < monthStart ? from : monthStart;
  const lunarTo = to > monthEnd ? to : monthEnd;
  useEffect(() => {
    if (!settings) return;
    let stale = false;
    api.almanac(lunarFrom, lunarTo).then(
      (list) => !stale && setDays(new Map(list.map((d) => [d.date, d]))),
      // Outside the supported range cells show an unavailable marker.
      (e) =>
        !stale &&
        (e instanceof ApiError && (e.status === 422 || e.status === 0)
          ? setDays(new Map())
          : fail(e)),
    );
    return () => {
      stale = true;
    };
  }, [api, lunarFrom, lunarTo, almanacKey, version, !settings]);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(
      () => setToastState(null),
      toast.undo ? UNDO_MS : 3500,
    );
    return () => clearTimeout(timer);
  }, [toast]);

  useEffect(() => {
    const track = (e: PointerEvent) => {
      pointer.current = { x: e.clientX, y: e.clientY };
    };
    // Leaving the page ends the undo window.
    const leave = () => held.current.forEach((entry) => entry.send(true));
    window.addEventListener('pointerdown', track, true);
    window.addEventListener('pointerup', track, true);
    window.addEventListener('pagehide', leave);
    return () => {
      window.removeEventListener('pointerdown', track, true);
      window.removeEventListener('pointerup', track, true);
      window.removeEventListener('pagehide', leave);
    };
  }, []);

  const items = useMemo(() => {
    // A guest who can also see the organizer's calendar gets both copies.
    const rooms = new Set(resources.map((r) => r.calendarId));
    const shown = occurrences.filter((o) => !removed.some((r) => r.hides(o)));
    const copies = shown.sort(
      (a, b) =>
        Number(rooms.has(b.calendarId)) - Number(rooms.has(a.calendarId)),
    );
    const unique = [
      ...new Map(
        copies.map((o) => [`${o.eventId}|${o.instanceKey}`, o]),
      ).values(),
    ];
    const counts = new Map<string, number>();
    for (const o of unique)
      counts.set(o.eventId, (counts.get(o.eventId) ?? 0) + 1);
    return unique.map((o) => {
      const item = toItem(
        o,
        calendars.find((c) => c.id === o.calendarId),
        timezone,
      );
      // Bookings are changed on their event, not on the room's calendar.
      if (rooms.has(o.calendarId) || offline) item.editable = false;
      // A one-off event gets a new instanceKey when it moves; keying it by
      // event keeps its element, and keyboard focus, in place after saving.
      return counts.get(o.eventId) === 1 ? { ...item, key: o.eventId } : item;
    });
  }, [occurrences, removed, calendars, resources, timezone, offline]);

  /** One write at a time; only the newest waiting choice is sent. */
  const saveSettings = (next: Settings) => {
    setSettings(next);
    unsent.current = next;
    if (writing.current) return;
    writing.current = true;
    void (async () => {
      while (unsent.current) {
        const sending = unsent.current;
        unsent.current = null;
        try {
          await api.saveSettings(sending);
          confirmed.current = sending;
          // Almanac toggles are applied by the server.
          reload();
        } catch (e) {
          // A newer choice carries this one and gets its own attempt.
          if (unsent.current) continue;
          setSettings(confirmed.current);
          fail(e);
        }
      }
      writing.current = false;
    })();
  };

  const lunarOf = useCallback(
    async (d: string) => (await api.almanac(d, addDays(d, 1)))[0],
    [api],
  );

  /** Writes in order, so each gesture reads what the previous one stored. */
  const saving = useRef<Promise<unknown>>(Promise.resolve());

  /**
   * Moving a one-off event changes its instanceKey, and the grid keeps the old
   * one until it refetches. Read the event itself in that window.
   */
  async function loadEvent(eventId: string, instanceKey: string) {
    try {
      return await api.event(eventId, instanceKey);
    } catch (e) {
      if (!(e instanceof ApiError) || e.status !== 404) throw e;
      const event = await api.event(eventId);
      if (event.repeat) throw e;
      return event;
    }
  }

  /** Writes a change; `scope` is meaningful only for a series. */
  async function persist(change: Change, scope: Scope, series: boolean) {
    const { eventId, instanceKey, before, edited, repeatChanged } = change;
    let master = edited;
    try {
      let body = edited;
      if (series) {
        if (scope === 'all') master = toInput(await api.event(eventId));
        const newDate = startDateOf(edited.when);
        const newLunarDay =
          isLunar(edited.repeat) && newDate !== startDateOf(before)
            ? await lunarOf(newDate)
            : undefined;
        body = inputForScope({
          scope,
          original: change.previous ?? change.editor?.saved,
          master,
          before,
          edited,
          repeatChanged,
          newLunarDay,
        });
      }
      await api.updateEvent(
        eventId,
        scope,
        body,
        scope === 'all' ? undefined : instanceKey,
      );
      // A one-off event's key follows its start. Adopt the new one now, so a
      // gesture made before the refetch asks for the right instance.
      if (!series) {
        const { when } = body;
        const next = isAllDay(when)
          ? when.startDate
          : new Date(when.start).toISOString();
        setOccurrences((list) =>
          list.map((o) =>
            o.eventId === eventId ? { ...o, instanceKey: next } : o,
          ),
        );
      }
      const { previous } = change;
      // "This and following" splits the series, which no single write undoes.
      const undo =
        previous && !(series && scope === 'following')
          ? () => revert(change, scope, series, master)
          : undefined;
      setToast(t('event.moved', { title: edited.title }), undo);
    } catch (e) {
      refused(
        e,
        change.editor && {
          ...change.editor,
          input: edited,
          repeatChanged,
          retryScope: series ? scope : undefined,
        },
      );
    }
    reload();
  }

  /** Writes back what was stored before a move or resize. */
  function revert(
    change: Change,
    scope: Scope,
    series: boolean,
    master: EventInput,
  ) {
    const { eventId, instanceKey, previous, edited } = change;
    const body = series && scope === 'all' ? master : previous!;
    // A moved one-off event now answers to its new start.
    const { when } = edited;
    const key = series
      ? instanceKey
      : isAllDay(when)
        ? when.startDate
        : new Date(when.start).toISOString();
    setToastState(null);
    saving.current = saving.current.then(async () => {
      try {
        await api.updateEvent(
          eventId,
          scope,
          body,
          scope === 'all' ? undefined : key,
        );
        if (!series) {
          const back = isAllDay(body.when)
            ? body.when.startDate
            : new Date(body.when.start).toISOString();
          setOccurrences((list) =>
            list.map((o) =>
              o.eventId === eventId
                ? { ...o, instanceKey: back, when: body.when }
                : o,
            ),
          );
        }
        setToast(t('event.undone'));
      } catch (e) {
        refused(e);
      }
      reload();
    });
  }

  /** Hides the event at once and deletes it when the undo window closes. */
  function remove(
    eventId: string,
    scope: Scope,
    instanceKey: string,
    title: string,
  ) {
    const entry = {
      id: Date.now() + Math.random(),
      title: title || t('event.untitled'),
      hides: (o: Occurrence) =>
        o.eventId === eventId &&
        (scope === 'all' ||
          (scope === 'this'
            ? o.instanceKey === instanceKey
            : o.instanceKey >= instanceKey)),
    } as Held;
    const forget = () => setRemoved((list) => list.filter((x) => x !== entry));
    const close = () => {
      clearTimeout(entry.timer);
      held.current = held.current.filter((x) => x !== entry);
    };
    entry.send = (leaving) => {
      close();
      // Redraws, dropping the undo button.
      setRemoved((list) => [...list]);
      const request = () =>
        api
          .deleteEvent(
            eventId,
            scope,
            scope === 'all' ? undefined : instanceKey,
          )
          .then(
            () => {
              setOccurrences((list) => list.filter((o) => !entry.hides(o)));
              forget();
              reload();
            },
            (e) => {
              forget();
              fail(e);
            },
          );
      // A closing page cannot wait for the queue.
      if (leaving) void request();
      else saving.current = saving.current.then(request);
    };
    entry.undo = () => {
      close();
      forget();
      setToast(t('event.undone'));
    };
    entry.timer = setTimeout(entry.send, UNDO_MS);
    held.current = [...held.current, entry];
    setRemoved((list) => [...list, entry]);
    setToastState(null);
  }

  /** Sends every delete still waiting. */
  const flush = (leaving?: boolean) =>
    held.current.forEach((entry) => entry.send(leaving));

  /** Keeps the form when a save fails; a refusal also says why. */
  function refused(e: unknown, editor?: Editing) {
    if (!(e instanceof ApiError) || e.status === 401) return fail(e);
    if (!editor && ![409, 422].includes(e.status)) return fail(e);
    const reason = e.status === 409 ? t('resource.conflictSave') : e.message;
    if (!editor) return setError(reason);
    const draft = {
      ...editor,
      saveError: editor.retryScope
        ? t('event.retryScope', {
            message: reason,
            scope: t(`scope.${editor.retryScope}`),
          })
        : reason,
    };
    setEditing((open) => {
      if (!open) return draft;
      parked.current.push(draft);
      return open;
    });
  }

  /** Asks for a scope when the stored event repeats. */
  function commit(change: Change, series: boolean) {
    if (!series) return persist(change, 'all', false);
    setScoping({
      action: 'edit',
      change,
      // A new rule cannot be stored on a single occurrence.
      scopes: change.repeatChanged
        ? ['following', 'all']
        : ['this', 'following', 'all'],
    });
  }

  function onChange(item: Item, delta: Delta) {
    const { when } = item.occ;
    const after = applyDelta(when, delta, timezone);
    // Show the new position while the event loads and saves.
    setOccurrences((list) =>
      list.map((o) => (o === item.occ ? { ...o, when: after } : o)),
    );
    saving.current = saving.current.then(() => change(item, delta));
    setPeek(null);
  }

  async function change(item: Item, delta: Delta) {
    const { eventId, instanceKey } = item.occ;
    try {
      const event = await loadEvent(eventId, instanceKey);
      await commit(
        {
          eventId,
          instanceKey,
          before: event.when,
          previous: toInput(event),
          edited: {
            ...toInput(event),
            when: applyDelta(event.when, delta, timezone),
          },
          repeatChanged: false,
        },
        !!event.repeat,
      );
    } catch (e) {
      fail(e);
      reload();
    }
  }

  const pointAnchor = (): Anchor => {
    const { x, y } = pointer.current;
    return { left: x, right: x, top: y - 20, bottom: y + 20 };
  };

  async function onOpen(item: Item) {
    const { eventId, instanceKey, calendarId } = item.occ;
    const calendar = calendars.find((c) => c.id === calendarId);
    const { answer } = item.occ;
    if (!offline && calendar?.effectiveRole === 'busy' && !answer)
      return setToast(t('event.hidden'));
    const chip = document.querySelector(`[data-key="${item.key}"]`);
    const anchor = chip?.getBoundingClientRect() ?? pointAnchor();
    const opened: Peek = { occ: item.occ, anchor, color: item.color };
    setQuick(null);
    setPeek(opened);
    if (offline) return;
    try {
      await saving.current;
      const event = await loadEvent(eventId, instanceKey);
      setPeek((now) => (now === opened ? { ...opened, event } : now));
    } catch (e) {
      setPeek(null);
      fail(e);
    }
  }

  /** A guest reads the event from a calendar they may not be able to edit. */
  const writableEvent = (occ: Occurrence, event: EventData) =>
    canEdit(
      calendars.find(
        (c) => c.id === (occ.answer ? event.calendarId : occ.calendarId),
      ),
    );

  function openEditor(from: Peek, proposing = false) {
    const { occ, event } = from;
    if (!event) return;
    setPeek(null);
    setEditing({
      input: toInput(event),
      target: {
        eventId: occ.eventId,
        instanceKey: occ.instanceKey,
        before: event.when,
      },
      readOnly: !writableEvent(occ, event),
      answer: occ.answer,
      proposing,
    });
  }

  function deletePeeked({ occ, event }: Peek) {
    if (!event) return;
    setPeek(null);
    if (event.repeat)
      return setScoping({
        action: 'delete',
        eventId: occ.eventId,
        instanceKey: occ.instanceKey,
        date: startDateOf(event.when),
        title: event.title,
      });
    remove(occ.eventId, 'all', occ.instanceKey, event.title);
  }

  /** The event a draft would become on the first calendar one may write. */
  function drafted(
    draft: Draft,
    preset: Partial<EventInput> = {},
  ): EventInput | undefined {
    if (offline) {
      setToast(t('offline.readOnly'));
      return;
    }
    const writable = personal.filter(canEdit);
    const calendar =
      writable.find((c) => visibleIds.split(',').includes(c.id)) ?? writable[0];
    if (!calendar) return;
    const at = (d: string, minutes: number) =>
      isoInZone(instantAt(d, minutes, timezone), timezone);
    return {
      calendarId: calendar.id,
      title: '',
      when: draft.allDay
        ? {
            startDate: draft.startDate,
            endDate: addDays(draft.endDate, 1),
            timezone,
          }
        : {
            start: at(draft.startDate, draft.startMinutes),
            end: at(draft.endDate, draft.endMinutes),
            timezone,
          },
      kind: 'event',
      busy: true,
      guests: [],
      resourceIds: [],
      reminders: [],
      ...preset,
    };
  }

  /** The full editor. */
  function onCreate(draft: Draft, preset?: Partial<EventInput>) {
    const input = drafted(draft, preset);
    if (!input) return;
    setQuick(null);
    setPeek(null);
    setEditing({ readOnly: false, input });
  }

  /** The popover for a slot picked on a grid. */
  function onQuick(draft: Draft) {
    const input = drafted(draft);
    if (!input) return;
    setPeek(null);
    setQuick({ draft, input, anchor: pointAnchor() });
  }

  const createNow = (preset?: Partial<EventInput>, allDay = false) =>
    onCreate(
      {
        startDate: date,
        endDate: date,
        allDay,
        startMinutes: 540,
        endMinutes: 600,
      },
      preset,
    );

  /**
   * Creates an event. After a failure without an answer the first request may
   * have landed, so a retry looks for it before sending another.
   */
  async function create(input: EventInput, current: Editing) {
    const { attempt } = current;
    try {
      const sent = attempt && (await landed(attempt));
      if (!sent) await api.createEvent(input);
      else if (JSON.stringify(input) !== JSON.stringify(attempt))
        await api.updateEvent(sent, 'all', input);
      reload();
    } catch (e) {
      const unknown =
        e instanceof ApiError && (e.status === 0 || e.status >= 500);
      refused(e, {
        ...current,
        input,
        attempt: attempt ?? (unknown ? input : undefined),
      });
    }
  }

  /** The id of an event matching an unanswered create, if it exists. */
  async function landed(attempt: EventInput) {
    const { when } = attempt;
    const [start, end] = isAllDay(when)
      ? [
          isoInZone(instantAt(when.startDate, 0, timezone), timezone),
          isoInZone(instantAt(when.endDate, 0, timezone), timezone),
        ]
      : [when.start, when.end];
    const found = await api.occurrences(start, end, [attempt.calendarId]);
    const starts = (w: When) =>
      isAllDay(w) ? w.startDate : Date.parse(w.start);
    return found.find(
      (o) => o.title === attempt.title && starts(o.when) === starts(when),
    )?.eventId;
  }

  function onSave(input: EventInput, changed: boolean) {
    const current = editing!;
    setEditing(null);
    if (!current.target) {
      void create(input, current);
      return;
    }
    const repeatChanged = changed || !!current.repeatChanged;
    const stored = current.saved ?? current.input;
    const change = {
      ...current.target,
      edited: input,
      repeatChanged,
      editor: { ...current, saved: stored },
    };
    const { retryScope } = current;
    if (retryScope && !(repeatChanged && retryScope === 'this')) {
      saving.current = saving.current.then(() =>
        persist(change, retryScope, true),
      );
      return;
    }
    saving.current = commit(change, !!stored.repeat) ?? saving.current;
  }

  function onDelete() {
    const { target, input } = editing!;
    setEditing(null);
    if (input.repeat)
      setScoping({
        action: 'delete',
        eventId: target!.eventId,
        instanceKey: target!.instanceKey,
        date: startDateOf(target!.before),
        title: input.title,
      });
    else remove(target!.eventId, 'all', target!.instanceKey, input.title);
  }

  /** Shows an event found by search or named by a notification. */
  async function reveal(eventId: string, occurrence?: Occurrence) {
    setPanel(null);
    setPage('calendar');
    try {
      const event = await api.event(eventId, occurrence?.instanceKey);
      const day = startDateOf(occurrence?.when ?? event.when);
      setDate(day);
      const calendar = calendars.find((c) => c.id === event.calendarId);
      setEditing({
        input: toInput(event),
        target: {
          eventId,
          instanceKey:
            occurrence?.instanceKey ??
            (isAllDay(event.when)
              ? event.when.startDate
              : new Date(event.when.start).toISOString()),
          before: event.when,
        },
        readOnly: !canEdit(calendar),
        answer: occurrence?.answer,
      });
    } catch (e) {
      fail(e);
    }
  }

  const act = (action: Action) => {
    if (action === 'help') return setPanel('keys');
    if (action === 'search' || action === 'tasks' || action === 'notices')
      return setPanel(action);
    if (action === 'undo')
      return (toast?.undo ?? held.current.at(-1)?.undo)?.();
    setPage('calendar');
    if (action === 'today') setDate('');
    else if (action === 'new') createNow();
    else if (action === 'prev') setDate(step(view, date, -1));
    else if (action === 'next') setDate(step(view, date, 1));
    else setView(action);
  };
  useShortcuts(act);

  const make = (kind: CreateKind) => {
    setDrawer(false);
    if (kind === 'task') return setPanel('tasks');
    if (kind === 'appointment') return setPage('schedules');
    setPage('calendar');
    if (kind === 'event') return createNow();
    createNow({ kind, title: t(`event.kind.${kind}`) }, kind === 'outOfOffice');
  };

  // The manifest's "new event" shortcut.
  const launched = useRef(false);
  useEffect(() => {
    if (launched.current || !calendars.length) return;
    launched.current = true;
    if (new URLSearchParams(window.location.search).get('do') === 'new')
      createNow();
  }, [calendars]);

  const tools = (
    <nav className="tools" aria-label={t('nav.tools')}>
      <button
        type="button"
        className="tool home"
        aria-current={!panel ? 'page' : undefined}
        onClick={() => {
          setPage('calendar');
          setPanel(null);
        }}
      >
        <span aria-hidden="true">▦</span>
        <em>{t('nav.calendar')}</em>
      </button>
      {(
        [
          ['search', '⌕', 'search.title'],
          ['tasks', '✓', 'tasks.title'],
          ['notices', '🔔', 'notices.title'],
        ] as const
      ).map(([key, icon, label]) => (
        <button
          type="button"
          className="tool"
          key={key}
          aria-label={
            key === 'notices' && unread
              ? t('notices.unread', { count: unread })
              : t(label)
          }
          title={t(label)}
          onClick={() => setPanel(key)}
        >
          <span aria-hidden="true">{icon}</span>
          <em>{t(label)}</em>
          {key === 'notices' && unread > 0 && (
            <b aria-hidden="true">{unread > 99 ? '99+' : unread}</b>
          )}
        </button>
      ))}
    </nav>
  );

  const viewProps: ViewProps = {
    date,
    today,
    items,
    days,
    onOpen: (item) => void onOpen(item),
    onChange,
    onCreate: onQuick,
    ghost: quick?.draft,
    onSelectDate: (d, next) => {
      setDate(d);
      if (next) setView(next);
    },
  };
  const lunarYear = days.get(date)?.lunarYear;
  const months = lunarMonths(view, date, days);

  return (
    <div className="app">
      <header className="topbar">
        <button
          type="button"
          className="icon-btn menu"
          aria-label={t('nav.menu')}
          aria-expanded={drawer}
          onClick={() => setDrawer(!drawer)}
        >
          ☰
        </button>
        <div className="brand">
          <img src="/icon-192.png" alt="" />
          <span>{t('app.name')}</span>
        </div>
        {page === 'calendar' ? (
          <>
            <div className="period">
              <button
                type="button"
                className="ghost"
                title={`${t('nav.today')} (T)`}
                onClick={() => setDate('')}
              >
                {t('nav.today')}
              </button>
              <button
                type="button"
                className="icon-btn"
                aria-label={t('nav.prev')}
                title={`${t('nav.prev')} (K)`}
                onClick={() => setDate(step(view, date, -1))}
              >
                ‹
              </button>
              <button
                type="button"
                className="icon-btn"
                aria-label={t('nav.next')}
                title={`${t('nav.next')} (J)`}
                onClick={() => setDate(step(view, date, 1))}
              >
                ›
              </button>
              <div className="heading">
                <h1>{heading(view, date)}</h1>
                {lunarYear && (
                  <small>
                    {months && t('lunar.month', { months })}
                    <span className={months ? 'era' : undefined}>
                      {months && ' · '}
                      {canChiYear(lunarYear)}
                    </span>
                  </small>
                )}
                <button
                  type="button"
                  className="jump"
                  aria-label={t('nav.jump')}
                  title={t('nav.jump')}
                  onClick={(e) =>
                    setJump({
                      anchor: e.currentTarget.getBoundingClientRect(),
                      month: date,
                    })
                  }
                >
                  ▾
                </button>
              </div>
            </div>
            <div
              className="segmented views"
              role="tablist"
              aria-label={t('view.switch')}
            >
              {VIEWS.map((v) => (
                <button
                  type="button"
                  role="tab"
                  key={v}
                  aria-selected={v === view}
                  title={`${t(`view.${v}`)} (${v[0]!.toUpperCase()})`}
                  onClick={() => setView(v)}
                >
                  {t(`view.${v}`)}
                </button>
              ))}
            </div>
          </>
        ) : (
          <div className="period">
            <button
              type="button"
              className="ghost"
              onClick={() => setPage('calendar')}
            >
              ‹ {t('nav.calendar')}
            </button>
            <div className="heading">
              <h1>
                {t(page === 'contacts' ? 'contacts.title' : 'booking.title')}
              </h1>
            </div>
          </div>
        )}
        {tools}
        <button
          type="button"
          className="icon-btn settings"
          aria-label={t('nav.settings')}
          onClick={() => setSettingsOpen(true)}
        >
          ⚙
        </button>
      </header>

      <aside
        className={drawer ? 'sidebar open' : 'sidebar'}
        onKeyDown={(e) => e.key === 'Escape' && setDrawer(false)}
      >
        <Sidebar
          user={user}
          date={date}
          today={today}
          days={days}
          calendars={personal}
          resources={resources}
          shownResources={shownResources}
          onToggleResource={toggleResource}
          page={page}
          onPage={(next) => {
            setPage(next);
            setDrawer(false);
          }}
          hidden={hidden}
          onSelectDate={(d) => {
            setPage('calendar');
            setDate(d);
            setDrawer(false);
          }}
          onToggle={(id) => {
            if (others.includes(id)) return toggleOther(id);
            if (!settings) return;
            const off = settings.hiddenCalendarIds;
            saveSettings({
              ...settings,
              hiddenCalendarIds: off.includes(id)
                ? off.filter((x) => x !== id)
                : [...off, id],
            });
          }}
          // The dialog saves the stored name, not the labelled one.
          onEditCalendar={(calendar) =>
            setCalendarDialog({
              calendar: own.find((c) => c.id === calendar?.id) ?? null,
            })
          }
          onCreate={make}
          offline={offline}
          onTool={(tool) => {
            setDrawer(false);
            setPanel(tool);
          }}
          onSchedule={() => {
            setDrawer(false);
            setScheduling(true);
          }}
        />
      </aside>
      {drawer && <div className="scrim" onClick={() => setDrawer(false)} />}

      <main className={`content view-${view}`} aria-busy={loading}>
        {error && (
          <div className="banner error" role="alert">
            {t('state.error', { message: error })}
            <button
              type="button"
              className="ghost small"
              onClick={() => {
                setError('');
                if (!settings) void loadSettings();
                reload();
              }}
            >
              {t('state.retry')}
            </button>
          </div>
        )}
        {offline && (
          <div className="banner offline" role="status">
            {connection.at
              ? t('offline.since', {
                  when: `${formatDate(zoned(connection.at, timezone).date)} ${formatTime(zoned(connection.at, timezone).minutes)}`,
                })
              : t('offline.nothing')}
          </div>
        )}
        {loading && !error && <p className="muted">{t('state.loading')}</p>}
        {page === 'contacts' && <ContactsPage api={api} />}
        {page === 'schedules' && (
          <SchedulesPage api={api} calendars={personal} timeZone={timezone} />
        )}
        {page === 'calendar' && (
          <>
            {view === 'month' && <MonthView {...viewProps} />}
            {(view === 'week' || view === 'day') && (
              <TimeGrid
                key={view}
                {...viewProps}
                timezone={timezone}
                dates={view === 'day' ? [date] : range(from, 7)}
              />
            )}
            {view === 'agenda' && <AgendaView {...viewProps} />}
            {view === 'year' && <YearView {...viewProps} />}
          </>
        )}
        <p id="kbd-hint" className="sr-only">
          {t('event.kbdHint')}
        </p>
      </main>
      {page === 'calendar' && !offline && (
        <button
          type="button"
          className="fab"
          aria-label={t('event.new')}
          onClick={() =>
            // A bottom sheet first; the full editor is one tap further.
            onQuick({
              startDate: date,
              endDate: date,
              allDay: false,
              startMinutes: 540,
              endMinutes: 600,
            })
          }
        >
          ＋
        </button>
      )}
      {(toast || removed.length > 0) && (
        <div className="toasts">
          {removed.map((entry) => (
            // Sent but not yet confirmed deletes can no longer be undone.
            <div
              className="toast"
              role="status"
              key={entry.id}
              hidden={!held.current.includes(entry)}
            >
              {t('event.deleted', { title: entry.title })}
              <button type="button" onClick={entry.undo}>
                {t('event.undo')}
              </button>
            </div>
          ))}
          {toast && (
            <div className="toast" role="status">
              {toast.text}
              {toast.undo && (
                <button type="button" onClick={toast.undo}>
                  {t('event.undo')}
                </button>
              )}
            </div>
          )}
        </div>
      )}
      {quick && (
        <QuickCreate
          key={JSON.stringify(quick.draft)}
          anchor={quick.anchor}
          initial={quick.input}
          calendars={personal.filter(canEdit)}
          timeZone={timezone}
          day={days.get(quick.draft.startDate)}
          onSave={(input) => {
            setQuick(null);
            void create(input, { readOnly: false, input });
          }}
          onMore={(input) => {
            setQuick(null);
            setEditing({ readOnly: false, input });
          }}
          onClose={() => setQuick(null)}
        />
      )}
      {peek && (
        <EventPopover
          key={`${peek.occ.eventId}|${peek.occ.instanceKey}`}
          api={api}
          anchor={peek.anchor}
          occurrence={peek.occ}
          event={peek.event}
          color={peek.color}
          calendarName={
            personal.concat(calendars).find((c) => c.id === peek.occ.calendarId)
              ?.name
          }
          timeZone={timezone}
          day={days.get(startDateOf(peek.occ.when))}
          resources={resources}
          canEdit={!!peek.event && writableEvent(peek.occ, peek.event)}
          offline={offline}
          onReplied={reload}
          onEdit={() => openEditor(peek)}
          onPropose={() => openEditor(peek, true)}
          onDelete={() => deletePeeked(peek)}
          onClose={() => setPeek(null)}
        />
      )}
      {jump && (
        <Popover
          label={t('nav.jump')}
          anchor={{ ...jump.anchor, left: 0, right: 0, top: 56 }}
          onClose={() => setJump(null)}
          className="date-jump"
        >
          <div className="mini-nav">
            {([-1, 1] as const).map((by) => (
              <button
                type="button"
                className="icon-btn"
                key={by}
                aria-label={`${t(by < 0 ? 'nav.prev' : 'nav.next')} – tháng`}
                onClick={() =>
                  setJump({ ...jump, month: addMonths(jump.month, by) })
                }
              >
                {by < 0 ? '‹' : '›'}
              </button>
            ))}
          </div>
          <MiniMonth
            title={`Tháng ${parts(jump.month).m}/${parts(jump.month).y}`}
            month={jump.month}
            selected={date}
            today={today}
            days={days}
            onSelect={(d) => {
              setDate(d);
              setJump(null);
            }}
          />
        </Popover>
      )}

      {/* A panel shows the same items; the cards would only cover it. */}
      {!panel && inbox.alerts.length > 0 && (
        <div className="alerts">
          {inbox.alerts.map((n) => (
            <div className="alert-card" role="alert" key={n.id}>
              <p>{n.message}</p>
              <div>
                {n.eventId && (
                  <button
                    type="button"
                    className="primary small"
                    onClick={() => {
                      void inbox.read([n.id]);
                      void reveal(n.eventId!);
                    }}
                  >
                    {t('notices.open')}
                  </button>
                )}
                <button
                  type="button"
                  className="ghost small"
                  onClick={() => void inbox.read([n.id])}
                >
                  {t('notices.dismiss')}
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
      {panel === 'search' && (
        <SearchPanel
          api={api}
          calendars={calendars}
          ids={visibleIds ? visibleIds.split(',') : []}
          from={from}
          to={to}
          date={date}
          timeZone={timezone}
          onPick={(o) => void reveal(o.eventId, o)}
          onClose={() => setPanel(null)}
        />
      )}
      {panel === 'tasks' && (
        <TasksPanel
          api={api}
          timeZone={timezone}
          offline={offline}
          onClose={() => setPanel(null)}
        />
      )}
      {panel === 'notices' && (
        <NoticesPanel
          notices={inbox.notices}
          timeZone={timezone}
          offline={offline}
          onRead={(ids) => void inbox.read(ids)}
          onOpen={(n) => {
            if (!n.read && !offline) void inbox.read([n.id]);
            if (n.eventId && !offline) void reveal(n.eventId);
          }}
          onClose={() => setPanel(null)}
        />
      )}
      {panel === 'ics' && (
        <IcsDialog
          api={api}
          calendars={personal}
          onImported={reload}
          onClose={() => setPanel(null)}
        />
      )}
      {panel === 'keys' && <ShortcutHelp onClose={() => setPanel(null)} />}
      {editing && (
        <EventEditor
          api={api}
          user={user}
          timeZone={timezone}
          initial={editing.input}
          eventId={editing.target?.eventId}
          readOnly={editing.readOnly}
          answer={editing.answer}
          proposing={editing.proposing}
          onReplied={reload}
          calendars={personal}
          resources={resources}
          saved={editing.saved}
          saveError={editing.saveError}
          lunarOf={lunarOf}
          onSave={onSave}
          onDelete={onDelete}
          onClose={() => setEditing(null)}
        />
      )}
      {scheduling && (
        <Scheduler
          api={api}
          user={user}
          timeZone={timezone}
          date={date}
          guests={[]}
          onClose={() => setScheduling(false)}
          onPick={(slot, guests) => {
            setScheduling(false);
            const start = zoned(slot.start, timezone);
            const end = zoned(slot.end, timezone);
            onCreate(
              {
                startDate: start.date,
                endDate: end.date,
                allDay: false,
                startMinutes: start.minutes,
                endMinutes: end.minutes,
              },
              { guests },
            );
          }}
        />
      )}
      {scoping?.action === 'edit' && (
        <ScopeDialog
          action="edit"
          date={startDateOf(scoping.change.before)}
          scopes={scoping.scopes}
          onPick={(scope) => {
            setScoping(null);
            saving.current = persist(scoping.change, scope, true);
          }}
          onClose={() => {
            setScoping(null);
            reload();
          }}
        />
      )}
      {scoping?.action === 'delete' && (
        <ScopeDialog
          action="delete"
          date={scoping.date}
          onPick={(scope) => {
            setScoping(null);
            const { eventId, instanceKey, title } = scoping;
            remove(eventId, scope, instanceKey, title);
          }}
          onClose={() => setScoping(null)}
        />
      )}
      {calendarDialog && (
        <CalendarDialog
          api={api}
          calendar={calendarDialog.calendar}
          ownUserId={user.id}
          onSaved={() => {
            setCalendarDialog(null);
            reload();
          }}
          onClose={() => setCalendarDialog(null)}
        />
      )}
      {settingsOpen && settings && (
        <SettingsDialog
          api={api}
          user={user}
          settings={settings}
          onChange={saveSettings}
          onAdjusted={reload}
          onLogout={() => {
            // Anything still waiting for undo is sent while signed in.
            flush();
            void saving.current.then(() =>
              api.logout().then(props.onLogout, fail),
            );
          }}
          onClose={() => setSettingsOpen(false)}
        />
      )}
    </div>
  );
}
