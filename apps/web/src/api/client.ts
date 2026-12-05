import { createApiClient } from '@vietcalendar/shared';
import { t } from '../i18n';
import type { MessageKey } from '../i18n';
import type {
  Adjustment,
  ScheduleInput,
  Schedule,
  Resource,
  PublicSchedule,
  Department,
  ContactInput,
  Contact,
  BookingInput,
  Booking,
  Attendee,
  AvailabilityInput,
  Busy,
  Calendar,
  CalendarInput,
  Day,
  EventData,
  EventInput,
  Grant,
  Group,
  ImportResult,
  Invitation,
  Notice,
  Task,
  TaskInput,
  Occurrence,
  Range,
  Reply,
  Scope,
  Settings,
  Timed,
  User,
} from '../lib/types';

export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
  ) {
    super(message);
  }
}

const STATUS: Partial<Record<number, MessageKey>> = {
  400: 'state.invalid',
  401: 'state.signedOut',
  403: 'state.forbidden',
  404: 'state.notFound',
  409: 'state.conflict',
  422: 'state.invalid',
};

type Result<T> = Promise<{ data?: T; error?: unknown; response: Response }>;

async function unwrap<T>(request: Result<T>): Promise<T> {
  let result;
  try {
    result = await request;
  } catch {
    throw new ApiError(t('state.offline'), 0);
  }
  const { data, response } = result;
  if (!response.ok)
    // Server messages are English; the status picks the Vietnamese copy.
    throw new ApiError(
      t(STATUS[response.status] ?? 'state.server', {
        status: response.status,
      }),
      response.status,
    );
  return data as T;
}

export function createApi(fetcher?: (request: Request) => Promise<Response>) {
  const client = createApiClient({
    // Absolute base so Request can be built outside a browser too.
    baseUrl: `${globalThis.location?.origin ?? 'http://localhost'}/api/v1`,
    ...(fetcher ? { fetch: fetcher } : {}),
  });
  const id = (value: string) => ({ params: { path: { id: value } } });
  const token = (value: string) => ({ params: { path: { token: value } } });
  const slug = (value: string) => ({ params: { path: { slug: value } } });
  return {
    me: () => unwrap<User>(client.GET('/me')),
    login: (email: string, password: string) =>
      unwrap<User>(client.POST('/auth/login', { body: { email, password } })),
    register: (name: string, email: string, password: string) =>
      unwrap<User>(
        client.POST('/auth/register', { body: { name, email, password } }),
      ),
    logout: () => unwrap(client.POST('/auth/logout')),
    settings: () => unwrap<Settings>(client.GET('/me/settings')),
    saveSettings: (body: Settings) =>
      unwrap<Settings>(client.PUT('/me/settings', { body })),
    calendars: () => unwrap<Calendar[]>(client.GET('/calendars')),
    createCalendar: (body: CalendarInput) =>
      unwrap<Calendar>(client.POST('/calendars', { body })),
    updateCalendar: (cal: string, body: CalendarInput) =>
      unwrap<Calendar>(client.PUT('/calendars/{id}', { ...id(cal), body })),
    deleteCalendar: (cal: string) =>
      unwrap(client.DELETE('/calendars/{id}', id(cal))),
    acl: (cal: string) =>
      unwrap<Grant[]>(client.GET('/calendars/{id}/acl', id(cal))),
    saveAcl: (cal: string, body: Grant[]) =>
      unwrap(client.PUT('/calendars/{id}/acl', { ...id(cal), body })),
    people: (search?: string) =>
      unwrap<User[]>(
        client.GET('/directory/people', {
          params: { query: search ? { search } : {} },
        }),
      ),
    groups: () =>
      unwrap<Group[]>(client.GET('/directory/groups', { params: {} })),
    occurrences: (start: string, end: string, calendarIds: string[]) =>
      unwrap<Occurrence[]>(
        client.GET('/occurrences', {
          params: { query: { start, end, calendarIds } },
        }),
      ),
    almanac: (start: string, end: string) =>
      unwrap<Day[]>(
        client.GET('/almanac', { params: { query: { start, end } } }),
      ),
    event: (eventId: string, instanceKey?: string) =>
      unwrap<EventData>(
        client.GET('/events/{id}', {
          params: {
            path: { id: eventId },
            query: instanceKey ? { instanceKey } : {},
          },
        }),
      ),
    createEvent: (body: EventInput) =>
      unwrap<EventData>(client.POST('/events', { body })),
    updateEvent: (
      eventId: string,
      scope: Scope,
      body: EventInput,
      instanceKey?: string,
    ) =>
      unwrap<EventData>(
        client.PUT('/events/{id}', {
          params: {
            path: { id: eventId },
            query: { scope, ...(instanceKey ? { instanceKey } : {}) },
          },
          body,
        }),
      ),
    deleteEvent: (eventId: string, scope: Scope, instanceKey?: string) =>
      unwrap(
        client.DELETE('/events/{id}', {
          // A delete held for undo is flushed as the page closes.
          keepalive: true,
          params: {
            path: { id: eventId },
            query: { scope, ...(instanceKey ? { instanceKey } : {}) },
          },
        }),
      ),
    attendees: (eventId: string) =>
      unwrap<Attendee[]>(client.GET('/events/{id}/attendees', id(eventId))),
    rsvp: (eventId: string, body: Reply) =>
      unwrap(client.PUT('/events/{id}/rsvp', { ...id(eventId), body })),
    propose: (eventId: string, body: Timed) =>
      unwrap(client.PUT('/events/{id}/proposal', { ...id(eventId), body })),
    availability: (body: AvailabilityInput) =>
      unwrap<Busy[]>(client.POST('/availability', { body })),
    suggestions: (body: AvailabilityInput) =>
      unwrap<Range[]>(client.POST('/suggestions', { body })),
    invitation: (value: string) =>
      unwrap<Invitation>(client.GET('/invites/{token}', token(value))),
    inviteRsvp: (value: string, body: Reply) =>
      unwrap<Invitation>(
        client.PUT('/invites/{token}/rsvp', { ...token(value), body }),
      ),
    invitePropose: (value: string, body: Timed) =>
      unwrap(
        client.PUT('/invites/{token}/proposal', { ...token(value), body }),
      ),
    departments: () =>
      unwrap<Department[]>(
        client.GET('/directory/departments', { params: {} }),
      ),
    contacts: () => unwrap<Contact[]>(client.GET('/contacts', { params: {} })),
    createContact: (body: ContactInput) =>
      unwrap<Contact>(client.POST('/contacts', { body })),
    updateContact: (contact: string, body: ContactInput) =>
      unwrap<Contact>(client.PUT('/contacts/{id}', { ...id(contact), body })),
    deleteContact: (contact: string) =>
      unwrap(client.DELETE('/contacts/{id}', id(contact))),
    resources: () => unwrap<Resource[]>(client.GET('/resources')),
    schedules: () => unwrap<Schedule[]>(client.GET('/schedules')),
    createSchedule: (body: ScheduleInput) =>
      unwrap<Schedule>(client.POST('/schedules', { body })),
    updateSchedule: (schedule: string, body: ScheduleInput) =>
      unwrap<Schedule>(
        client.PUT('/schedules/{id}', { ...id(schedule), body }),
      ),
    deleteSchedule: (schedule: string) =>
      unwrap(client.DELETE('/schedules/{id}', id(schedule))),
    publicSchedule: (value: string) =>
      unwrap<PublicSchedule>(client.GET('/public/{slug}', slug(value))),
    publicSlots: (value: string, start: string, end: string) =>
      unwrap<Range[]>(
        client.GET('/public/{slug}/slots', {
          params: { path: { slug: value }, query: { start, end } },
        }),
      ),
    book: (value: string, body: BookingInput) =>
      unwrap<Booking>(
        client.POST('/public/{slug}/bookings', { ...slug(value), body }),
      ),
    booking: (value: string) =>
      unwrap<Booking>(client.GET('/bookings/{token}', token(value))),
    reschedule: (value: string, start: string) =>
      unwrap<Booking>(
        client.PUT('/bookings/{token}', {
          ...token(value),
          body: { start },
        }),
      ),
    cancelBooking: (value: string) =>
      unwrap(client.DELETE('/bookings/{token}', token(value))),
    myRsvp: (eventId: string) =>
      unwrap<Invitation>(client.GET('/events/{id}/rsvp', id(eventId))),
    search: (
      start: string,
      end: string,
      calendarIds: string[],
      search: string,
    ) =>
      unwrap<Occurrence[]>(
        client.GET('/occurrences', {
          params: { query: { start, end, calendarIds, search } },
        }),
      ),
    tasks: () => unwrap<Task[]>(client.GET('/tasks')),
    createTask: (body: TaskInput) =>
      unwrap<Task>(client.POST('/tasks', { body })),
    updateTask: (task: string, body: TaskInput) =>
      unwrap<Task>(client.PUT('/tasks/{id}', { ...id(task), body })),
    deleteTask: (task: string) =>
      unwrap(client.DELETE('/tasks/{id}', id(task))),
    notices: () => unwrap<Notice[]>(client.GET('/notifications')),
    readNotice: (notice: string) =>
      unwrap(client.PUT('/notifications/{id}/read', id(notice))),
    exportCalendar: (cal: string) =>
      unwrap<string>(
        client.GET('/calendars/{id}/export', {
          ...id(cal),
          parseAs: 'text',
        }),
      ),
    /** Refusals carry the server's reason, which names the bad entry. */
    importCalendar: async (cal: string, text: string) => {
      const request = client.POST('/calendars/{id}/import', {
        ...id(cal),
        body: text,
        bodySerializer: (body: string) => body,
        headers: { 'content-type': 'text/calendar' },
      });
      const { error, response } = await request.catch(() => {
        throw new ApiError(t('state.offline'), 0);
      });
      const reason = (error as { message?: string } | undefined)?.message;
      if (response.status === 422 && reason)
        throw new ApiError(reason, response.status);
      return unwrap<ImportResult>(request);
    },
    adjustments: () => unwrap<Adjustment[]>(client.GET('/adjustments')),
    createAdjustment: (body: Omit<Adjustment, 'id'>) =>
      unwrap<Adjustment>(client.POST('/adjustments', { body })),
    deleteAdjustment: (adjustment: string) =>
      unwrap(client.DELETE('/adjustments/{id}', id(adjustment))),
  };
}
export type Api = ReturnType<typeof createApi>;
