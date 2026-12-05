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
import { createOffline, memoryStore } from '../src/lib/offline';
import { createMockServer } from './fake/server';

let server: ReturnType<typeof createMockServer>;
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
});

async function signIn(
  client = api,
  connection?: Parameters<typeof App>[0]['connection'],
) {
  await client.login('an@vietcalendar.test', 'matkhau123');
  render(<App api={client} connection={connection} />);
  await pickView('Tuần');
  // Buttons and shortcuts need the calendar list.
  await waitFor(() =>
    expect(
      document.querySelector('.calendar-row:not(.holidays)'),
    ).not.toBeNull(),
  );
}
const key = (value: string) => fireEvent.keyDown(document.body, { key: value });
const title = () => screen.getByRole('heading', { level: 1 }).textContent;

test('keyboard shortcuts move around and stay out of text fields', async () => {
  await signIn();
  key('m');
  expect(title()).toBe('Tháng 12, 2026');
  key('j');
  expect(title()).toBe('Tháng 1, 2027');
  key('t');
  expect(title()).toBe('Tháng 12, 2026');
  key('?');
  const help = screen.getByRole('dialog', { name: 'Phím tắt' });
  key('w');
  expect(title()).toBe('Tháng 12, 2026');
  fireEvent.click(within(help).getByRole('button', { name: 'Đóng' }));
  key('n');
  expect(title()).toBe('Tháng 1, 2027');
  key('p');
  key('c');
  const editor = await screen.findByRole('dialog', { name: 'Tạo sự kiện' });
  fireEvent.keyDown(within(editor).getByLabelText('Tiêu đề'), { key: 'd' });
  expect(title()).toBe('Tháng 12, 2026');
});

test('adds, completes and removes tasks', async () => {
  await signIn();
  key('v');
  const panel = screen.getByRole('dialog', { name: 'Việc cần làm' });
  fireEvent.change(within(panel).getByLabelText('Việc mới'), {
    target: { value: 'Mua hoa cúng' },
  });
  fireEvent.click(
    within(panel).getByRole('button', { name: '+ Hạn và nhắc việc' }),
  );
  fireEvent.change(within(panel).getByLabelText('Hạn'), {
    target: { value: '03/12/2026' },
  });
  fireEvent.click(within(panel).getByRole('button', { name: 'Thêm việc' }));
  const overdue = await within(panel).findByRole('region', { name: 'Quá hạn' });
  fireEvent.click(
    within(overdue).getByRole('checkbox', { name: 'Hoàn thành Mua hoa cúng' }),
  );
  fireEvent.click(
    await within(panel).findByRole('button', { name: /Đã xong \(1\)/ }),
  );
  fireEvent.click(
    within(panel).getByRole('button', { name: 'Xóa việc Mua hoa cúng' }),
  );
  await within(panel).findByText(/Không còn việc nào/);
});

test('searches the shown range and opens a result', async () => {
  await signIn();
  key('/');
  const panel = screen.getByRole('dialog', { name: 'Tìm kiếm' });
  fireEvent.change(within(panel).getByRole('searchbox'), {
    target: { value: 'thiết kế' },
  });
  const result = await within(panel).findByRole('button', {
    name: /Duyệt thiết kế/,
  });
  expect(result.querySelector('mark')!.textContent).toBe('thiết kế');
  fireEvent.click(result);
  await screen.findByRole('dialog', { name: 'Sửa sự kiện' });
});

test('offline shows the saved calendar read-only', async () => {
  let online = true;
  const offline = createOffline(async (request) => {
    if (!online) throw new TypeError('offline');
    return server(request);
  }, memoryStore());
  const client = createApi(offline.fetch);
  await signIn(client, offline);
  await waitFor(() =>
    expect(
      document.querySelector('[data-event="Họp giao ban"]'),
    ).not.toBeNull(),
  );
  cleanup();
  online = false;
  render(<App api={client} connection={offline} />);
  await screen.findByText(/Đang ngoại tuyến · dữ liệu lưu lúc/);
  const event = await waitFor(() => {
    const node = document.querySelector<HTMLElement>(
      '[data-event="Họp giao ban"]',
    );
    expect(node).not.toBeNull();
    return node!;
  });
  expect(screen.queryByRole('button', { name: 'Tạo' })).toHaveProperty(
    'disabled',
    true,
  );
  fireEvent.click(event);
  expect(
    screen.getByRole('dialog', { name: 'Chi tiết sự kiện' }).textContent,
  ).toContain('chỉ xem');
});
