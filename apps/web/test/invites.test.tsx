// @vitest-environment jsdom
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from '@testing-library/react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { createApi } from '../src/api/client';
import type { Api } from '../src/api/client';
import { App } from '../src/App';
import { inviteToken } from './fake/invites';
import { createMockServer } from './fake/server';

let server: ReturnType<typeof createMockServer>;
let api: Api;
const TODAY = '2026-12-04';
const AN = 'an@vietcalendar.test';
const BINH = 'binh@vietcalendar.test';
const OUTSIDE = 'khach@example.com';

/** Picks a view from the header dropdown. */
async function pickView(name: string) {
  fireEvent.click(await screen.findByRole('button', { name: /^Chế độ xem/ }));
  fireEvent.click(screen.getByRole('menuitemradio', { name }));
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date(`${TODAY}T03:00:00Z`));
  localStorage.clear();
  const memory = new Map<string, string>();
  server = createMockServer(
    {
      getItem: (k) => memory.get(k) ?? null,
      setItem: (k, v) => void memory.set(k, v),
    },
    TODAY,
  );
  api = createApi(server);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  window.history.pushState({}, '', '/');
});

async function signIn(email = AN) {
  await api.login(email, 'matkhau123');
  render(<App api={api} />);
  await pickView('Tuần');
  // Buttons and shortcuts need the calendar list.
  await waitFor(() =>
    expect(
      document.querySelector('.calendar-row:not(.holidays)'),
    ).not.toBeNull(),
  );
}
/** Autocomplete rows only; native selects have options too. */
const suggestion = (scope: HTMLElement, name?: RegExp) =>
  within(scope)
    .queryAllByRole('listbox', { name: 'Gợi ý khách mời' })
    .flatMap((list) => within(list).queryAllByRole('option', { name }));
const found = (scope: HTMLElement, name: RegExp) =>
  waitFor(() => {
    const [option] = suggestion(scope, name);
    expect(option).toBeDefined();
    return option!;
  });
const eventNamed = (title: string) =>
  waitFor(() => {
    const node = document.querySelector<HTMLElement>(`[data-event="${title}"]`);
    expect(node).not.toBeNull();
    return node!;
  });

/** A meeting of An's on Thursday 14:00 with a colleague and an outsider. */
async function meeting() {
  await api.login(AN, 'matkhau123');
  return api.createEvent({
    calendarId: 'cal-work',
    title: 'Họp dự án',
    when: {
      start: '2026-12-03T14:00:00+07:00',
      end: '2026-12-03T15:00:00+07:00',
      timezone: 'Asia/Ho_Chi_Minh',
    },
    kind: 'event',
    busy: true,
    guests: [{ email: BINH, name: 'Trần Thu Bình' }, { email: OUTSIDE }],
    resourceIds: [],
    reminders: [],
  });
}

test('guest editor autocompletes people, groups and outside addresses', async () => {
  await signIn();
  fireEvent.click(await eventNamed('Duyệt thiết kế trang chủ'));
  fireEvent.click(await screen.findByRole('button', { name: 'Sửa' }));
  const dialog = await screen.findByRole('dialog', { name: 'Sửa sự kiện' });
  const input = within(dialog).getByRole('combobox', { name: 'Khách mời' });

  // Diacritics are optional, and the organizer is not offered.
  fireEvent.change(input, { target: { value: 'binh' } });
  fireEvent.click(await found(dialog, /Trần Thu Bình/));
  // The group adds only members not already listed.
  fireEvent.change(input, { target: { value: 'nhom' } });
  expect(suggestion(dialog)).toHaveLength(0);
  fireEvent.change(input, { target: { value: OUTSIDE } });
  fireEvent.keyDown(input, { key: 'Enter' });
  fireEvent.change(input, { target: { value: 'sai@' } });
  fireEvent.keyDown(input, { key: 'Enter' });
  expect(within(dialog).getByRole('alert').textContent).toContain('sai@');

  fireEvent.click(within(dialog).getByRole('button', { name: 'Lưu' }));
  await waitFor(async () => {
    const saved = (
      await api.occurrences(
        '2026-12-01T00:00:00+07:00',
        '2026-12-02T00:00:00+07:00',
        ['cal-work'],
      )
    ).find((o) => o.title === 'Duyệt thiết kế trang chủ')!;
    expect((await api.event(saved.eventId)).guests).toEqual([
      { email: BINH, name: 'Trần Thu Bình' },
      { email: OUTSIDE },
    ]);
  });
});

test('an outside guest answers with a note and proposes a time', async () => {
  const event = await meeting();
  await api.logout();
  window.history.pushState(
    {},
    '',
    `/invites/${encodeURIComponent(inviteToken(event.id, OUTSIDE))}`,
  );
  render(<App api={api} />);
  await screen.findByRole('heading', { name: 'Họp dự án' });
  const answers = screen.getByRole('form', { name: 'Phản hồi của bạn' });
  fireEvent.click(
    within(answers).getByRole('button', { name: 'Gửi phản hồi' }),
  );
  expect(within(answers).getByRole('alert').textContent).toContain('chọn');
  fireEvent.click(within(answers).getByRole('radio', { name: 'Có thể' }));
  fireEvent.change(within(answers).getByLabelText(/Lời nhắn/), {
    target: { value: 'Tôi đến trễ' },
  });
  fireEvent.click(
    within(answers).getByRole('button', { name: 'Gửi phản hồi' }),
  );
  await screen.findByText('Câu trả lời hiện tại: Có thể');

  fireEvent.click(screen.getByRole('button', { name: 'Đề xuất giờ khác' }));
  fireEvent.change(screen.getByLabelText('Từ'), {
    target: { value: '16:00' },
  });
  fireEvent.change(screen.getByLabelText('Đến'), {
    target: { value: '17:00' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Gửi đề xuất' }));
  await screen.findByText(/Bạn đã đề xuất:/);

  await api.login(AN, 'matkhau123');
  const outsider = (await api.attendees(event.id)).find(
    (a) => a.email === OUTSIDE,
  )!;
  expect(outsider).toMatchObject({ answer: 'maybe', note: 'Tôi đến trễ' });
  expect(outsider.proposal).toBeDefined();
});

test('a broken invitation link says so', async () => {
  window.history.pushState({}, '', '/invites/nope');
  render(<App api={api} />);
  expect((await screen.findByRole('alert')).textContent).toContain(
    'không hợp lệ',
  );
});

test('a guest proposes from their calendar and the organizer applies it', async () => {
  const event = await meeting();
  await api.logout();
  await signIn(BINH);
  const mine = await eventNamed('Họp dự án');
  expect(mine.getAttribute('aria-label')).toContain('Chưa trả lời');
  fireEvent.click(mine);
  const view = await screen.findByRole('dialog', { name: 'Chi tiết sự kiện' });
  fireEvent.click(
    await within(view).findByRole('button', { name: 'Đề xuất giờ khác' }),
  );
  const propose = await screen.findByRole('dialog', {
    name: 'Chi tiết sự kiện',
  });
  fireEvent.change(within(propose).getByLabelText('Từ'), {
    target: { value: '16:00' },
  });
  fireEvent.change(within(propose).getByLabelText('Đến'), {
    target: { value: '17:00' },
  });
  fireEvent.click(within(propose).getByRole('button', { name: 'Gửi đề xuất' }));
  await within(propose).findByText(/Đã gửi đề xuất/);
  cleanup();

  await api.logout();
  await signIn(AN);
  fireEvent.click(await eventNamed('Họp dự án'));
  fireEvent.click(await screen.findByRole('button', { name: 'Sửa' }));
  const editor = await screen.findByRole('dialog', { name: 'Sửa sự kiện' });
  fireEvent.click(
    await within(editor).findByRole('button', {
      name: `Dùng giờ ${BINH} đề xuất`,
    }),
  );
  fireEvent.click(within(editor).getByRole('button', { name: 'Lưu' }));
  await waitFor(async () =>
    expect((await api.event(event.id)).when).toMatchObject({
      start: '2026-12-03T16:00:00+07:00',
      end: '2026-12-03T17:00:00+07:00',
    }),
  );
  cleanup();

  await api.logout();
  await signIn(BINH);
  fireEvent.click(await eventNamed('Họp dự án'));
  fireEvent.click(await screen.findByRole('button', { name: 'Xem chi tiết' }));
  const again = await screen.findByRole('dialog', {
    name: 'Chi tiết sự kiện',
  });
  fireEvent.click(await within(again).findByRole('radio', { name: 'Tham dự' }));
  fireEvent.change(within(again).getByLabelText(/Lời nhắn/), {
    target: { value: 'Hẹn gặp' },
  });
  fireEvent.click(within(again).getByRole('button', { name: 'Gửi phản hồi' }));
  await waitFor(async () =>
    expect(
      (await eventNamed('Họp dự án')).getAttribute('aria-label'),
    ).toContain('Tham dự'),
  );

  // The guest reads their own answer and note back.
  fireEvent.click(within(again).getByRole('button', { name: 'Đóng' }));
  fireEvent.click(await eventNamed('Họp dự án'));
  fireEvent.click(await screen.findByRole('button', { name: 'Xem chi tiết' }));
  const later = await screen.findByRole('dialog', {
    name: 'Chi tiết sự kiện',
  });
  expect(await within(later).findByLabelText(/Lời nhắn/)).toHaveProperty(
    'value',
    'Hẹn gặp',
  );
});

test('working hours are validated and saved', async () => {
  await signIn();
  fireEvent.click(screen.getByRole('button', { name: 'Cài đặt' }));
  const end = await screen.findByLabelText('Thứ Hai: kết thúc');
  const save = screen.getByRole('button', { name: 'Lưu giờ làm việc' });
  fireEvent.change(end, { target: { value: '07:00' } });
  fireEvent.click(save);
  expect(screen.getByRole('alert').textContent).toContain('sau bắt đầu');
  fireEvent.change(end, { target: { value: '12:00' } });
  fireEvent.click(
    screen.getByRole('button', { name: 'Thêm khung giờ Thứ Hai' }),
  );
  fireEvent.click(save);
  await waitFor(async () =>
    expect(
      (await api.settings()).workingHours.filter((w) => w.weekday === 1),
    ).toEqual([
      { weekday: 1, start: '08:30', end: '12:00' },
      { weekday: 1, start: '18:00', end: '19:00' },
    ]),
  );
});

test('focus and out-of-office blocks open prefilled', async () => {
  await signIn();
  fireEvent.click(screen.getByRole('button', { name: 'Tạo' }));
  fireEvent.click(screen.getByRole('menuitem', { name: 'Vắng mặt' }));
  const dialog = await screen.findByRole('dialog', { name: 'Tạo sự kiện' });
  expect(within(dialog).getByLabelText('Loại')).toHaveProperty(
    'value',
    'outOfOffice',
  );
  expect(
    within(dialog).getByRole('checkbox', { name: 'Cả ngày' }),
  ).toHaveProperty('checked', true);
  expect(
    within(dialog).getByRole('checkbox', { name: 'Hiển thị là bận' }),
  ).toHaveProperty('disabled', true);
});

test('the assistant compares colleagues and fills a suggested slot', async () => {
  await signIn();
  fireEvent.click(screen.getByRole('button', { name: 'Tạo' }));
  fireEvent.click(screen.getByRole('menuitem', { name: 'Tìm giờ chung' }));
  const assistant = await screen.findByRole('dialog', {
    name: 'Tìm giờ chung',
  });
  const input = within(assistant).getByRole('combobox', {
    name: 'Đồng nghiệp',
  });
  // Only directory accounts have calendars to compare.
  fireEvent.change(input, { target: { value: OUTSIDE } });
  expect(suggestion(assistant)).toHaveLength(0);
  fireEvent.change(input, { target: { value: 'binh' } });
  fireEvent.click(await found(assistant, /Trần Thu Bình/));
  await waitFor(() =>
    expect(document.querySelectorAll('.fb-col')).toHaveLength(2),
  );
  // 04/12: An focuses 14–17 and Bình's team demo is 10–11.
  await within(assistant).findByRole('img', {
    name: 'Trần Thu Bình bận 10:00–11:00',
  });
  const slot = await within(assistant).findByRole('button', {
    name: 'Thứ Sáu, 04/12/2026, 08:30–09:30',
  });
  // A colleague without a shared calendar is named, not treated as free.
  fireEvent.change(input, { target: { value: 'chi' } });
  fireEvent.click(await found(assistant, /Hoàng Chi/));
  await within(assistant).findByText(/Chưa chia sẻ lịch bận.*Lê Hoàng Chi/);
  fireEvent.click(
    await within(assistant).findByRole('button', {
      name: slot.textContent!,
    }),
  );
  const editor = await screen.findByRole('dialog', { name: 'Tạo sự kiện' });
  expect(within(editor).getByLabelText('Giờ Bắt đầu')).toHaveProperty(
    'value',
    '08:30',
  );
  expect(within(editor).getByTitle(BINH).textContent).toContain('Bình');
});
