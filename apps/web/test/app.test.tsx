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
import { ApiError, createApi } from '../src/api/client';
import type { Api } from '../src/api/client';
import { createMockServer } from './fake/server';
import { App } from '../src/App';

let api: Api;
const TODAY = '2026-12-04';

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
  api = createApi(
    createMockServer(
      {
        getItem: (k) => memory.get(k) ?? null,
        setItem: (k, v) => void memory.set(k, v),
      },
      TODAY,
    ),
  );
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

async function signIn(view = 'Tuần') {
  render(
    <App
      api={api}
      demo={{ email: 'an@vietcalendar.test', password: 'matkhau123' }}
    />,
  );
  fireEvent.click(await screen.findByRole('button', { name: 'Đăng nhập' }));
  await pickView(view);
  // Buttons and shortcuts need the calendar list.
  await waitFor(() =>
    expect(
      document.querySelector('.calendar-row:not(.holidays)'),
    ).not.toBeNull(),
  );
}

const events = (title: string) => [
  ...document.querySelectorAll<HTMLElement>(`[data-event="${title}"]`),
];
const found = (title: string) =>
  waitFor(() => {
    expect(events(title).length).toBeGreaterThan(0);
    return events(title)[0]!;
  });

const occurrences = async (title: string) =>
  (
    await api.occurrences(
      '2026-11-01T00:00:00+07:00',
      '2027-03-01T00:00:00+07:00',
      ['cal-work', 'cal-home', 'cal-me', 'cal-team'],
    )
  )
    .filter((o) => o.title === title)
    .map((o) => ('start' in o.when ? o.when.start : o.when.startDate))
    .sort();

test('rejects a wrong password in Vietnamese', async () => {
  render(<App api={api} />);
  fireEvent.change(await screen.findByLabelText('Email'), {
    target: { value: 'an@vietcalendar.test' },
  });
  fireEvent.change(screen.getByLabelText('Mật khẩu'), {
    target: { value: 'sai' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Đăng nhập' }));
  expect((await screen.findByRole('alert')).textContent).toContain('chưa đúng');
});

test('all five views render with lunar dates', async () => {
  await signIn('Tháng');
  await waitFor(() =>
    expect(screen.getAllByTitle(/âm lịch/).length).toBeGreaterThan(40),
  );
  for (const [tab, heading] of [
    ['Ngày', 'Thứ Sáu, 04/12/2026'],
    ['Tuần', 'Th 11 – Th 12, 2026'],
    ['Tháng', 'Tháng 12, 2026'],
    ['Lịch biểu', '04/12 – 02/01/2027'],
    ['Năm', 'Năm 2026'],
  ]) {
    await pickView(tab);
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe(heading);
  }
  // Twelve mini months, each day with its lunar label.
  await waitFor(() =>
    expect(
      document.querySelectorAll('.year button .lunar[title*="âm"]').length,
    ).toBe(365),
  );
});

test('hiding a calendar removes its events and is saved', async () => {
  await signIn();
  await found('Họp giao ban');
  fireEvent.click(screen.getByRole('checkbox', { name: 'Công việc' }));
  await waitFor(() => expect(events('Họp giao ban')).toHaveLength(0));
  expect((await api.settings()).hiddenCalendarIds).toEqual(['cal-work']);
});

test('keyboard move of a series asks for scope and moves one occurrence', async () => {
  await signIn();
  const before = await occurrences('Họp giao ban');
  const first = await found('Họp giao ban');
  fireEvent.keyDown(first, { key: 'ArrowDown' });
  fireEvent.keyDown(events('Họp giao ban')[0]!, { key: 'Enter' });
  const dialog = await screen.findByRole('dialog', {
    name: 'Áp dụng thay đổi cho',
  });
  expect(within(dialog).getByRole('status').textContent).toContain(
    '30/11/2026',
  );
  fireEvent.click(within(dialog).getByRole('button', { name: 'Xác nhận' }));
  await waitFor(async () => {
    const after = await occurrences('Họp giao ban');
    expect(after).toContain('2026-11-30T09:15:00+07:00');
    expect(after.slice(1)).toEqual(before.slice(1));
  });
});

test.each([
  ['Sự kiện này và các sự kiện sau', '2026-11-30T09:00:00+07:00'],
  ['Tất cả sự kiện trong chuỗi', '2026-11-30T09:15:00+07:00'],
])('scope "%s" from the second week', async (scope, firstStart) => {
  await signIn();
  await found('Họp giao ban');
  fireEvent.click(screen.getByRole('button', { name: 'Sau' }));
  await waitFor(() =>
    expect(events('Họp giao ban')[0]!.getAttribute('aria-label')).toContain(
      '07/12/2026',
    ),
  );
  fireEvent.keyDown(events('Họp giao ban')[0]!, { key: 'ArrowDown' });
  fireEvent.keyDown(events('Họp giao ban')[0]!, { key: 'Enter' });
  fireEvent.click(await screen.findByRole('radio', { name: scope }));
  fireEvent.click(screen.getByRole('button', { name: 'Xác nhận' }));
  await waitFor(async () => {
    const after = await occurrences('Họp giao ban');
    expect(after[0]).toBe(firstStart);
    expect(after).toContain('2026-12-07T09:15:00+07:00');
    expect(after).toContain('2027-01-04T09:15:00+07:00');
  });
});

test('creates a yearly lunar giỗ from the editor', async () => {
  await signIn('Tháng');
  fireEvent.click(
    await screen.findByRole('button', {
      name: 'Tạo sự kiện ngày 18/12/2026',
    }),
  );
  // The cell opens the quick popover; the full editor is one step further.
  fireEvent.click(await screen.findByRole('button', { name: 'Thêm tùy chọn' }));
  const dialog = await screen.findByRole('dialog', { name: 'Tạo sự kiện' });
  fireEvent.change(within(dialog).getByLabelText('Tiêu đề'), {
    target: { value: 'Giỗ bà' },
  });
  fireEvent.change(within(dialog).getByLabelText('Lặp lại'), {
    target: { value: 'lunarYearly' },
  });
  // 18/12/2026 is the 10th of lunar month 11.
  await waitFor(() =>
    expect(
      (within(dialog).getByLabelText('Ngày âm') as HTMLInputElement).value,
    ).toBe('10'),
  );
  expect(
    (within(dialog).getByLabelText('Tháng âm') as HTMLInputElement).value,
  ).toBe('11');
  fireEvent.click(within(dialog).getByRole('button', { name: 'Lưu' }));
  await found('Giỗ bà');
  expect(await occurrences('Giỗ bà')).toEqual(['2026-12-18T09:00:00+07:00']);
  const next = await api.occurrences(
    '2027-01-01T00:00:00+07:00',
    '2028-01-01T00:00:00+07:00',
    ['cal-work'],
  );
  expect(next.filter((o) => o.title === 'Giỗ bà')).toHaveLength(1);
});

test('editor shows dd/mm/yyyy and rejects a bad range', async () => {
  await signIn();
  fireEvent.click(await found('Duyệt thiết kế trang chủ'));
  fireEvent.click(await screen.findByRole('button', { name: 'Sửa' }));
  const dialog = await screen.findByRole('dialog', { name: 'Sửa sự kiện' });
  const end = within(dialog).getByLabelText('Kết thúc') as HTMLInputElement;
  expect(end.value).toBe('01/12/2026');
  fireEvent.change(end, { target: { value: '30/11/2026' } });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Lưu' }));
  expect(within(dialog).getByRole('alert').textContent).toContain(
    'sau bắt đầu',
  );
});

test('shares a calendar with a person', async () => {
  await signIn();
  fireEvent.click(
    await screen.findByRole('button', {
      name: 'Sửa và chia sẻ “Gia đình”',
    }),
  );
  fireEvent.change(await screen.findByLabelText('Thêm người hoặc nhóm'), {
    target: { value: 'user:u-binh' },
  });
  fireEvent.change(screen.getByLabelText('Quyền của Trần Thu Bình'), {
    target: { value: 'edit' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Lưu' }));
  await waitFor(async () =>
    expect(await api.acl('cal-home')).toContainEqual({
      principalType: 'user',
      principalId: 'u-binh',
      role: 'edit',
    }),
  );
});

test('a second move before the refetch still saves', async () => {
  const plain = api.occurrences;
  let hold = false;
  api.occurrences = (...args) =>
    hold ? new Promise(() => {}) : plain(...args);
  await signIn();
  const event = await found('Duyệt thiết kế trang chủ');
  hold = true;
  const nudge = () => {
    const node = events('Duyệt thiết kế trang chủ')[0]!;
    fireEvent.keyDown(node, { key: 'ArrowDown' });
    fireEvent.keyDown(events('Duyệt thiết kế trang chủ')[0]!, { key: 'Enter' });
  };
  expect(event).toBeDefined();
  nudge();
  nudge();
  hold = false;
  await waitFor(async () =>
    expect(await occurrences('Duyệt thiết kế trang chủ')).toEqual([
      '2026-12-01T10:30:00+07:00',
    ]),
  );
});

test('quick create saves with Enter on the picked day', async () => {
  await signIn('Tháng');
  fireEvent.click(
    await screen.findByRole('button', { name: 'Tạo sự kiện ngày 18/12/2026' }),
  );
  const quick = screen.getByRole('dialog', { name: 'Tạo nhanh' });
  const title = within(quick).getByLabelText('Tiêu đề');
  expect(document.activeElement).toBe(title);
  fireEvent.change(title, { target: { value: 'Ăn tối' } });
  fireEvent.submit(title.closest('form')!);
  await found('Ăn tối');
  expect(await occurrences('Ăn tối')).toEqual(['2026-12-18T09:00:00+07:00']);
});

test('delete can be undone before anything is sent', async () => {
  const sent = vi.spyOn(api, 'deleteEvent');
  await signIn();
  fireEvent.click(await found('Duyệt thiết kế trang chủ'));
  fireEvent.click(await screen.findByRole('button', { name: 'Xóa' }));
  expect(events('Duyệt thiết kế trang chủ')).toHaveLength(0);
  fireEvent.click(screen.getByRole('button', { name: 'Hoàn tác' }));
  await found('Duyệt thiết kế trang chủ');
  expect(sent).not.toHaveBeenCalled();
});

test('a move can be undone', async () => {
  await signIn();
  const node = await found('Duyệt thiết kế trang chủ');
  fireEvent.keyDown(node, { key: 'ArrowDown' });
  fireEvent.keyDown(events('Duyệt thiết kế trang chủ')[0]!, { key: 'Enter' });
  fireEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
  await screen.findByText('Đã hoàn tác.');
  expect(await occurrences('Duyệt thiết kế trang chủ')).toEqual([
    '2026-12-01T10:00:00+07:00',
  ]);
});

test('a save that fails keeps the draft and does not create twice', async () => {
  const send = api.createEvent;
  // The request lands, but its answer is lost.
  const lost = vi
    .spyOn(api, 'createEvent')
    .mockImplementationOnce(async (b) => {
      await send(b);
      throw new ApiError('Mất kết nối', 0);
    });
  await signIn('Tháng');
  fireEvent.click(
    await screen.findByRole('button', { name: 'Tạo sự kiện ngày 18/12/2026' }),
  );
  fireEvent.change(screen.getByLabelText('Tiêu đề'), {
    target: { value: 'Ăn tối' },
  });
  fireEvent.submit(screen.getByLabelText('Tiêu đề').closest('form')!);
  const editor = await screen.findByRole('dialog', { name: 'Tạo sự kiện' });
  expect(within(editor).getByLabelText('Tiêu đề')).toHaveProperty(
    'value',
    'Ăn tối',
  );
  fireEvent.click(within(editor).getByRole('button', { name: 'Lưu' }));
  await found('Ăn tối');
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(lost).toHaveBeenCalledTimes(1);
  expect(await occurrences('Ăn tối')).toHaveLength(1);
});

test('a second delete leaves the first one undoable', async () => {
  const sent = vi.spyOn(api, 'deleteEvent');
  await signIn();
  for (const title of ['Duyệt thiết kế trang chủ', 'Gọi khách hàng Nhật']) {
    fireEvent.click(await found(title));
    fireEvent.click(await screen.findByRole('button', { name: 'Xóa' }));
  }
  const undo = screen.getAllByRole('button', { name: 'Hoàn tác' });
  expect(undo).toHaveLength(2);
  fireEvent.click(undo[0]!);
  await found('Duyệt thiết kế trang chủ');
  expect(events('Gọi khách hàng Nhật')).toHaveLength(0);
  expect(sent).not.toHaveBeenCalled();
});

test('settings are written one at a time and keep the newest choice', async () => {
  const send = api.saveSettings;
  let release = () => {};
  const save = vi
    .spyOn(api, 'saveSettings')
    .mockImplementationOnce(async (body) => {
      await new Promise<void>((resolve) => (release = resolve));
      return send(body);
    });
  await signIn();
  const box = (name: string) => screen.getByRole('checkbox', { name });
  fireEvent.click(box('Công việc'));
  fireEvent.click(box('Gia đình'));
  fireEvent.click(box('Công việc'));
  expect(save).toHaveBeenCalledTimes(1);
  release();
  await waitFor(() => expect(save).toHaveBeenCalledTimes(2));
  await waitFor(async () =>
    expect((await api.settings()).hiddenCalendarIds).toEqual(['cal-home']),
  );
});

test('a dialog holds focus, blocks the page and closes with Escape', async () => {
  await signIn();
  const opener = screen.getByRole('button', { name: 'Nhập / xuất .ics' });
  opener.focus();
  fireEvent.click(opener);
  const dialog = screen.getByRole('dialog', { name: 'Nhập / xuất .ics' });
  const close = within(dialog).getByRole('button', { name: 'Đóng' });
  expect(document.activeElement).toBe(close);
  expect(opener.closest('[inert]')).not.toBeNull();
  fireEvent.keyDown(close, { key: 'Tab', shiftKey: true });
  expect(dialog.contains(document.activeElement)).toBe(true);
  expect(document.activeElement).not.toBe(close);
  // Focus lost to the page, as when a pressed button disables itself.
  (document.activeElement as HTMLElement).blur();
  fireEvent.keyDown(document.body, { key: 'Escape' });
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(document.querySelector('[inert]')).toBeNull();
  expect(document.activeElement).toBe(opener);
});

test('other people’s calendars are named and off until chosen', async () => {
  const list = api.calendars;
  vi.spyOn(api, 'calendars').mockImplementation(async () => [
    ...(await list()),
    {
      id: 'cal-binh',
      name: 'Lịch cá nhân',
      color: '#226844',
      orgDefault: 'details',
      effectiveRole: 'details',
      ownerId: 'u-binh',
    },
    {
      id: 'cal-chi',
      name: 'Chỉ bận',
      color: '#226844',
      orgDefault: 'busy',
      effectiveRole: 'busy',
      ownerId: 'u-chi',
    },
  ]);
  await signIn();
  const box = (await screen.findByRole('checkbox', {
    name: 'Lịch cá nhân · Trần Thu Bình',
  })) as HTMLInputElement;
  expect(box.checked).toBe(false);
  // Busy-only calendars are left to "Tìm người".
  expect(screen.queryByRole('checkbox', { name: /^Chỉ bận/ })).toBeNull();
  fireEvent.click(box);
  expect(box.checked).toBe(true);
  expect(localStorage.getItem('vietcalendar-others-u-an')).toContain(
    'cal-binh',
  );
});
