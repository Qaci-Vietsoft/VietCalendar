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
import { Modal } from './ui';
import { formatWhen } from '../lib/format';

const VIEWS = ['day', 'week', 'month', 'year', 'agenda'] as const;
export type View = (typeof VIEWS)[number];
export type Page = 'calendar' | 'contacts' | 'schedules';

interface Change {
  eventId: string;
  instanceKey: string;
  before: When;
  edited: EventInput;
  repeatChanged: boolean;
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
}

function storedView(): View {
  try {
    const saved = localStorage.getItem('vietcalendar-view') as View;
    if (VIEWS.includes(saved)) return saved;
  } catch {
    /* storage can be blocked */
  }
  return window.matchMedia?.('(max-width: 720px)').matches ? 'month' : 'week';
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
  const [toast, setToast] = useState('');
  const [drawer, setDrawer] = useState(false);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [scoping, setScoping] = useState<
    | { action: 'edit'; change: Change; scopes: Scope[] }
    | { action: 'delete'; eventId: string; instanceKey: string; date: string }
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
  /** An occurrence tapped while offline, shown from the saved snapshot. */
  const [glance, setGlance] = useState<Occurrence | null>(null);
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

  useEffect(() => {
    api.settings().then(setSettings, fail);
  }, [api]);

  useEffect(() => {
    api.calendars().then(setCalendars, fail);
  }, [api, version]);

  useEffect(() => {
    api.resources().then(setResources, fail);
  }, [api]);

  const resourceCalendars = new Set(resources.map((r) => r.calendarId));
  /** Calendars people keep; a room's calendar only mirrors its bookings. */
  const personal = calendars.filter((c) => !resourceCalendars.has(c.id));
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
      if (!settings) api.settings().then(setSettings, fail);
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
        : !settings?.hiddenCalendarIds.includes(c.id),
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
    const timer = setTimeout(() => setToast(''), 3500);
    return () => clearTimeout(timer);
  }, [toast]);

  const items = useMemo(() => {
    // A guest who can also see the organizer's calendar gets both copies.
    const rooms = new Set(resources.map((r) => r.calendarId));
    const copies = [...occurrences].sort(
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
  }, [occurrences, calendars, resources, timezone, offline]);

  const saveSettings = (next: Settings) => {
    const previous = settings;
    setSettings(next);
    api.saveSettings(next).then(
      // Almanac toggles are applied by the server.
      () => reload(),
      (e) => {
        setSettings(previous);
        fail(e);
      },
    );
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
    try {
      let body = edited;
      if (series) {
        const master =
          scope === 'all' ? toInput(await api.event(eventId)) : edited;
        const newDate = startDateOf(edited.when);
        const newLunarDay =
          isLunar(edited.repeat) && newDate !== startDateOf(before)
            ? await lunarOf(newDate)
            : undefined;
        body = inputForScope({
          scope,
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
      setToast(t('event.moved', { title: edited.title }));
    } catch (e) {
      refused(e, change.editor && { ...change.editor, input: edited });
    }
    reload();
  }

  /** Keeps the form when a save is refused, e.g. the room was just taken. */
  function refused(e: unknown, editor?: Editing) {
    if (!(e instanceof ApiError) || ![409, 422].includes(e.status))
      return fail(e);
    const message = e.status === 409 ? t('resource.conflictSave') : e.message;
    if (editor) setEditing({ ...editor, saveError: message });
    else setError(message);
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

  async function onOpen(item: Item) {
    const { eventId, instanceKey, calendarId } = item.occ;
    if (offline) return setGlance(item.occ);
    const calendar = calendars.find((c) => c.id === calendarId);
    const { answer } = item.occ;
    if (calendar?.effectiveRole === 'busy' && !answer)
      return setToast(t('event.hidden'));
    try {
      await saving.current;
      const event = await loadEvent(eventId, instanceKey);
      setEditing({
        input: toInput(event),
        target: { eventId, instanceKey, before: event.when },
        // A guest reads the event from a calendar they may not be able to edit.
        readOnly: !canEdit(
          answer ? calendars.find((c) => c.id === event.calendarId) : calendar,
        ),
        answer,
      });
    } catch (e) {
      fail(e);
    }
  }

  function onCreate(draft: Draft, preset: Partial<EventInput> = {}) {
    if (offline) return setToast(t('offline.readOnly'));
    const writable = personal.filter(canEdit);
    const calendar =
      writable.find((c) => visibleIds.split(',').includes(c.id)) ?? writable[0];
    if (!calendar) return;
    const at = (d: string, minutes: number) =>
      isoInZone(instantAt(d, minutes, timezone), timezone);
    setEditing({
      readOnly: false,
      input: {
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
      },
    });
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

  function onSave(input: EventInput, repeatChanged: boolean) {
    const current = editing!;
    setEditing(null);
    if (!current.target) {
      api
        .createEvent(input)
        .then(reload, (e) => refused(e, { ...current, input }));
      return;
    }
    saving.current =
      commit(
        {
          ...current.target,
          edited: input,
          repeatChanged,
          editor: { ...current, saved: current.saved ?? current.input },
        },
        !!(current.saved ?? current.input).repeat,
      ) ?? saving.current;
  }

  function onDelete() {
    const { target, input } = editing!;
    if (!input.repeat && !confirm(t('event.confirmDelete'))) return;
    setEditing(null);
    if (input.repeat)
      setScoping({
        action: 'delete',
        eventId: target!.eventId,
        instanceKey: target!.instanceKey,
        date: startDateOf(target!.before),
      });
    else api.deleteEvent(target!.eventId, 'all').then(reload, fail);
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
    setPage('calendar');
    if (action === 'today') setDate('');
    else if (action === 'new') createNow();
    else if (action === 'prev') setDate(step(view, date, -1));
    else if (action === 'next') setDate(step(view, date, 1));
    else setView(action);
  };
  useShortcuts(act);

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
    onCreate: (draft) => onCreate(draft),
    onSelectDate: (d, next) => {
      setDate(d);
      if (next) setView(next);
    },
  };
  const lunarYear = days.get(date)?.lunarYear;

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
                onClick={() => setDate('')}
              >
                {t('nav.today')}
              </button>
              <button
                type="button"
                className="icon-btn"
                aria-label={t('nav.prev')}
                onClick={() => setDate(step(view, date, -1))}
              >
                ‹
              </button>
              <button
                type="button"
                className="icon-btn"
                aria-label={t('nav.next')}
                onClick={() => setDate(step(view, date, 1))}
              >
                ›
              </button>
              <div className="heading">
                <h1>{heading(view, date)}</h1>
                {lunarYear && <small>{canChiYear(lunarYear)}</small>}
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
          hidden={settings?.hiddenCalendarIds ?? []}
          onSelectDate={(d) => {
            setPage('calendar');
            setDate(d);
            setDrawer(false);
          }}
          onToggle={(id) => {
            if (!settings) return;
            const hidden = settings.hiddenCalendarIds;
            saveSettings({
              ...settings,
              hiddenCalendarIds: hidden.includes(id)
                ? hidden.filter((x) => x !== id)
                : [...hidden, id],
            });
          }}
          onEditCalendar={(calendar) => setCalendarDialog({ calendar })}
          onCreate={() => {
            setDrawer(false);
            createNow();
          }}
          onBlockTime={(kind) => {
            setDrawer(false);
            createNow(
              { kind, title: t(`event.kind.${kind}`) },
              kind === 'outOfOffice',
            );
          }}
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
                if (!settings) api.settings().then(setSettings, fail);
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
          onClick={() => createNow()}
        >
          ＋
        </button>
      )}
      {toast && (
        <div className="toast" role="status">
          {toast}
        </div>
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
      {glance && (
        <Modal title={t('event.view')} onClose={() => setGlance(null)}>
          <h3>{glance.title || t('event.untitled')}</h3>
          <p>{formatWhen(glance.when, timezone)}</p>
          <p className="muted">
            {calendars.find((c) => c.id === glance.calendarId)?.name}
          </p>
          <p className="notice">{t('offline.readOnly')}</p>
        </Modal>
      )}
      {editing && (
        <EventEditor
          api={api}
          user={user}
          timeZone={timezone}
          initial={editing.input}
          eventId={editing.target?.eventId}
          readOnly={editing.readOnly}
          answer={editing.answer}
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
            api
              .deleteEvent(
                scoping.eventId,
                scope,
                scope === 'all' ? undefined : scoping.instanceKey,
              )
              .then(reload, fail);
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
          onLogout={() => void api.logout().then(props.onLogout, fail)}
          onClose={() => setSettingsOpen(false)}
        />
      )}
    </div>
  );
}
