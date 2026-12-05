// @vitest-environment jsdom
import {
  cleanup,
  configure,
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
import { createMockServer } from './fake/server';

// The first room check also loads the recurrence module.
configure({ asyncUtilTimeout: 5000 });

let api: Api;
const TODAY = '2026-12-04';

/** Picks a view from the header dropdown. */
async function pickView(name: string) {
  fireEvent.click(await screen.findByRole('button', { name: /^Chế độ xem/ }));
  fireEvent.click(screen.getByRole('menuitemradio', { name }));
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date(`${TODAY}T01:00:00Z`));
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
  vi.restoreAllMocks();
  window.history.pushState({}, '', '/');
});

async function signIn() {
  await api.login('an@vietcalendar.test', 'matkhau123');
  render(<App api={api} />);
  await pickView('Tuần');
  // Buttons and shortcuts need the calendar list.
  await waitFor(() =>
    expect(
      document.querySelector('.calendar-row:not(.holidays)'),
    ).not.toBeNull(),
  );
}
const newEvent = async () => {
  fireEvent.click(screen.getByRole('button', { name: 'Tạo' }));
  fireEvent.click(screen.getByRole('menuitem', { name: 'Sự kiện' }));
  return screen.findByRole('dialog', { name: 'Tạo sự kiện' });
};

test('filters rooms, shows a conflict and keeps the form on refusal', async () => {
  await signIn();
  await api.createEvent({
    calendarId: 'cal-work',
    title: 'Giữ phòng',
    when: {
      start: '2026-12-04T09:00:00+07:00',
      end: '2026-12-04T10:00:00+07:00',
      timezone: 'Asia/Ho_Chi_Minh',
    },
    kind: 'event',
    busy: true,
    guests: [],
    resourceIds: ['room-sen'],
    reminders: [],
  });
  const dialog = await newEvent();
  fireEvent.change(within(dialog).getByLabelText('Tiêu đề'), {
    target: { value: 'Phỏng vấn' },
  });
  fireEvent.click(
    await within(dialog).findByRole('button', {
      name: 'Đặt phòng, thiết bị',
    }),
  );
  const capacity = within(dialog).getByLabelText('Sức chứa tối thiểu');
  fireEvent.change(capacity, { target: { value: '6' } });
  expect(
    within(dialog).queryByRole('checkbox', { name: 'Phòng Trúc' }),
  ).toBeNull();
  await within(dialog).findByText('Đã đặt');
  fireEvent.click(within(dialog).getByRole('checkbox', { name: 'Phòng Sen' }));
  expect(within(dialog).getByRole('alert').textContent).toContain('Phòng Sen');
  fireEvent.click(within(dialog).getByRole('button', { name: 'Lưu' }));

  // The server refuses; the editor comes back with everything typed.
  await screen.findByText(/Chọn giờ hoặc phòng khác/);
  const again = screen.getByRole('dialog', { name: 'Tạo sự kiện' });
  expect(within(again).getByLabelText('Tiêu đề')).toHaveProperty(
    'value',
    'Phỏng vấn',
  );
  fireEvent.change(within(again).getByLabelText('Giờ Bắt đầu'), {
    target: { value: '10:00' },
  });
  fireEvent.change(within(again).getByLabelText('Giờ Kết thúc'), {
    target: { value: '11:00' },
  });
  fireEvent.click(within(again).getByRole('button', { name: 'Lưu' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  await waitFor(() =>
    expect(document.querySelector('[data-event="Phỏng vấn"]')).not.toBeNull(),
  );
});

test('manages contacts and offers them to guests once', async () => {
  vi.spyOn(window, 'confirm').mockReturnValue(true);
  await signIn();
  fireEvent.click(screen.getByRole('button', { name: 'Danh bạ' }));
  fireEvent.change(await screen.findByLabelText('Tên liên hệ'), {
    target: { value: 'Cô Tư' },
  });
  const email = screen.getByLabelText('Email liên hệ');
  fireEvent.change(email, { target: { value: 'chuba@example.test' } });
  fireEvent.click(screen.getByRole('button', { name: 'Thêm liên hệ' }));
  await screen.findByText('Email này đã có trong danh bạ.');
  fireEvent.change(email, { target: { value: 'cotu@example.test' } });
  fireEvent.click(screen.getByRole('button', { name: 'Thêm liên hệ' }));
  await screen.findByRole('heading', { name: 'Cô Tư' });
  fireEvent.click(screen.getByRole('button', { name: 'Xóa Chú Ba' }));
  await waitFor(() =>
    expect(screen.queryByRole('heading', { name: 'Chú Ba' })).toBeNull(),
  );

  fireEvent.click(screen.getByRole('button', { name: 'Lịch' }));
  const dialog = await newEvent();
  const input = within(dialog).getByRole('combobox', { name: 'Khách mời' });
  const rows = () =>
    within(dialog)
      .queryAllByRole('listbox', { name: 'Gợi ý khách mời' })
      .flatMap((list) => within(list).queryAllByRole('option'))
      .map((o) => o.textContent);
  fireEvent.change(input, { target: { value: 'tu' } });
  await waitFor(() =>
    expect(rows()).toEqual(['Cô Tưcotu@example.test · danh bạ']),
  );
  // A contact who is also in the directory appears once.
  fireEvent.change(input, { target: { value: 'binh@' } });
  await waitFor(() =>
    expect(rows()).toEqual(['Trần Thu Bìnhbinh@vietcalendar.test']),
  );
});

test('creates an appointment schedule', async () => {
  await signIn();
  fireEvent.click(screen.getByRole('button', { name: 'Lịch hẹn' }));
  await screen.findByRole('heading', { name: 'Tư vấn' });
  fireEvent.click(screen.getByRole('button', { name: 'Tạo lịch hẹn' }));
  const dialog = screen.getByRole('dialog', { name: 'Tạo lịch hẹn' });
  fireEvent.change(within(dialog).getByLabelText('Tên lịch hẹn'), {
    target: { value: 'Tư vấn' },
  });
  expect(within(dialog).getByLabelText('Đường dẫn công khai')).toHaveProperty(
    'value',
    'tu-van',
  );
  fireEvent.click(within(dialog).getByRole('button', { name: 'Lưu' }));
  await within(dialog).findByText('Đường dẫn này đã được dùng.');
  fireEvent.change(within(dialog).getByLabelText('Đường dẫn công khai'), {
    target: { value: 'tu-van-2' },
  });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Lưu' }));
  await waitFor(async () =>
    expect(await api.schedules()).toContainEqual(
      expect.objectContaining({ slug: 'tu-van-2', durationMinutes: 30 }),
    ),
  );
});

test('a visitor books, moves and cancels without an account', async () => {
  vi.spyOn(window, 'confirm').mockReturnValue(true);
  window.history.pushState({}, '', '/book/tu-van');
  render(<App api={api} />);
  await screen.findByRole('heading', { name: 'Tư vấn' });
  // Visitors see their own zone, so the labels depend on the machine.
  const time = async (index: number) => {
    const group = await screen.findByRole('radiogroup', { name: 'Chọn giờ' });
    return within(group).getAllByRole('radio')[index]!;
  };
  fireEvent.click(await time(0));
  fireEvent.click(screen.getByRole('button', { name: 'Xác nhận đặt lịch' }));
  expect(screen.getByRole('alert').textContent).toContain('email');
  fireEvent.change(screen.getByLabelText('Họ và tên'), {
    target: { value: 'Khách' },
  });
  fireEvent.change(screen.getByLabelText('Email'), {
    target: { value: 'khach@example.com' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Xác nhận đặt lịch' }));
  const manage = await screen.findByRole('link', {
    name: 'Đổi hoặc hủy lịch hẹn',
  });
  cleanup();

  window.history.pushState({}, '', manage.getAttribute('href')!);
  render(<App api={api} />);
  await screen.findByText('Đã xác nhận');
  fireEvent.click(screen.getByRole('button', { name: 'Đổi giờ' }));
  // The booked time is gone, so the first one left is a different slot.
  const next = await time(0);
  const label = next.textContent!;
  fireEvent.click(next);
  fireEvent.click(screen.getByRole('button', { name: /^Đổi sang/ }));
  await screen.findByText('Đã đổi giờ hẹn.');
  expect(screen.getByLabelText('Thời gian').textContent).toContain(`${label}–`);
  fireEvent.click(screen.getByRole('button', { name: 'Hủy lịch hẹn' }));
  await screen.findByText('Đã hủy');
  expect(screen.queryByRole('button', { name: 'Đổi giờ' })).toBeNull();
});
