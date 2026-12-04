import { createApiClient } from '@vietcalendar/shared';
import { t } from '../i18n';
import type { MessageKey } from '../i18n';
import type {
  Adjustment,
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
  Invitation,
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
    people: () =>
      unwrap<User[]>(client.GET('/directory/people', { params: {} })),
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
    adjustments: () => unwrap<Adjustment[]>(client.GET('/adjustments')),
    createAdjustment: (body: Omit<Adjustment, 'id'>) =>
      unwrap<Adjustment>(client.POST('/adjustments', { body })),
    deleteAdjustment: (adjustment: string) =>
      unwrap(client.DELETE('/adjustments/{id}', id(adjustment))),
  };
}
export type Api = ReturnType<typeof createApi>;
