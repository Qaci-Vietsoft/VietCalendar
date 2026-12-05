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
import { inkOn } from '../src/lib/color';
import { markdown } from '../src/lib/markdown';
import { accessTo, subtract } from '../src/lib/people';
import { createMockServer } from './fake/server';

let api: Api;
const TODAY = '2026-12-04';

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
  delete (globalThis as { showTour?: boolean }).showTour;
  window.history.pushState(null, '', '/');
});

async function signIn() {
  await api.login('an@vietcalendar.test', 'matkhau123');
  const view = render(<App api={api} />);
  await waitFor(() =>
    expect(
      document.querySelector('.calendar-row:not(.holidays)'),
    ).not.toBeNull(),
  );
  return view;
}

test('cuts known events out of busy time', () => {
  expect(
    subtract(
      [[0, 10]],
      [
        [6, 12],
        [2, 4],
      ],
    ),
  ).toEqual([
    [0, 2],
    [4, 6],
  ]);
});

test('tells what a colleague shares, ignoring rooms', () => {
  const calendar = (id: string, effectiveRole: 'busy' | 'details') => ({
    id,
    effectiveRole,
    ownerId: 'b',
    name: id,
    color: '#000000',
    orgDefault: 'none' as const,
  });
  const list = [calendar('own', 'busy'), calendar('room', 'details')];
  expect(accessTo({ id: 'b' }, list, new Set(['room'])).access).toBe('busy');
  expect(accessTo({ id: 'b' }, list, new Set()).detailed).toEqual(['room']);
  expect(accessTo({ id: 'c' }, list, new Set()).access).toBe('none');
});

test('keeps chip text readable on any calendar colour', () => {
  expect(inkOn('#0f6e5c')).toBe('#ffffff');
  expect(inkOn('#ffd54f')).toBe('#16181a');
});

test('renders help Markdown without injecting HTML', () => {
  const { container } = render(
    <>
      {markdown('# A\n\n- **b** <img>\n  - nested\n\n| c |\n| --- |\n| `D` |')}
    </>,
  );
  expect(container.querySelector('li ul li')!.textContent).toBe('nested');
  expect(container.querySelector('h1')!.textContent).toBe('A');
  expect(container.querySelector('li b')!.textContent).toBe('b');
  expect(container.querySelector('img')).toBeNull();
  expect(container.querySelector('td kbd')!.textContent).toBe('D');
});

test('finds a colleague, overlays them and removes them', async () => {
  const asked = vi.spyOn(api, 'availability');
  await signIn();
  const field = screen.getByRole('combobox', { name: 'Tìm người' });
  fireEvent.change(field, { target: { value: 'bình' } });
  await screen.findByRole('option', { name: /Trần Thu Bình/ });
  fireEvent.keyDown(field, { key: 'Enter' });
  const row = await screen.findByRole('checkbox', {
    name: 'Xem lịch của Trần Thu Bình',
  });
  await waitFor(() =>
    expect(asked).toHaveBeenCalledWith(
      expect.objectContaining({ userIds: ['u-binh'] }),
    ),
  );
  expect(localStorage.getItem('vietcalendar-people-u-an')).toContain('u-binh');
  fireEvent.click(screen.getByRole('button', { name: 'Bỏ Trần Thu Bình' }));
  expect(row.isConnected).toBe(false);
});

test('the help menu opens the manual, and its list changes article', async () => {
  await signIn();
  fireEvent.click(screen.getByRole('button', { name: 'Trợ giúp' }));
  fireEvent.click(screen.getByRole('menuitem', { name: 'Hướng dẫn sử dụng' }));
  expect(window.location.pathname).toBe('/help/bat-dau');
  const toc = screen.getByRole('navigation', { name: 'Hướng dẫn sử dụng' });
  fireEvent.click(within(toc).getByRole('link', { name: /Tìm người/ }));
  expect(window.location.pathname).toBe('/help/tim-nguoi');
  expect(
    screen.getByRole('heading', { level: 1, name: 'Tìm người' }),
  ).toBeDefined();
  fireEvent.click(screen.getByRole('button', { name: 'Lịch' }));
  expect(window.location.pathname).toBe('/');
});

test('the tour shows once, can be skipped and replayed', async () => {
  (globalThis as { showTour?: boolean }).showTour = true;
  const first = await signIn();
  const tour = () => screen.queryByRole('region', { name: 'Giới thiệu nhanh' });
  expect(tour()!.textContent).toContain('1 / 4');
  fireEvent.click(screen.getByRole('button', { name: 'Tiếp' }));
  expect(tour()!.textContent).toContain('2 / 4');
  fireEvent.click(screen.getByRole('button', { name: 'Bỏ qua' }));
  expect(tour()).toBeNull();
  first.unmount();
  await signIn();
  expect(tour()).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'Trợ giúp' }));
  fireEvent.click(screen.getByRole('menuitem', { name: 'Xem lại giới thiệu' }));
  expect(tour()).not.toBeNull();
});

test('the lunar choice is kept on the device', async () => {
  const first = await signIn();
  const app = () => document.querySelector('.app')!.getAttribute('data-lunar');
  expect(app()).toBe('key');
  fireEvent.click(screen.getByRole('button', { name: 'Cài đặt và công cụ' }));
  fireEvent.click(screen.getByRole('menuitem', { name: 'Cài đặt' }));
  fireEvent.click(await screen.findByRole('radio', { name: 'Ẩn' }));
  first.unmount();
  await signIn();
  expect(app()).toBe('off');
});

test('the header button and L flip the lunar choice', async () => {
  const first = await signIn();
  const app = () => document.querySelector('.app')!.getAttribute('data-lunar');
  const button = () => screen.getByRole('button', { name: 'Hiện lịch âm' });
  expect(button().getAttribute('aria-pressed')).toBe('false');
  expect(button().title).toBe('Hiện lịch âm (L)');
  fireEvent.click(button());
  expect(app()).toBe('all');
  expect(button().getAttribute('aria-pressed')).toBe('true');
  expect(button().title).toBe('Ẩn bớt lịch âm (L)');
  first.unmount();
  await signIn();
  expect(app()).toBe('all');
  fireEvent.keyDown(window, { key: 'l' });
  expect(app()).toBe('key');
  fireEvent.keyDown(window, { key: 'l' });
  expect(app()).toBe('all');
});

/** The quick popover, from the shortcut-free phone and month "+" path. */
async function quickCreate() {
  fireEvent.click(screen.getByRole('button', { name: 'Tạo sự kiện' }));
  return screen.findByRole('dialog', { name: 'Tạo nhanh' });
}

test('quick create adds a task from its tab, with undo', async () => {
  const sent = vi.spyOn(api, 'createTask');
  await signIn();
  const quick = await quickCreate();
  fireEvent.click(within(quick).getByRole('tab', { name: 'Việc cần làm' }));
  fireEvent.click(within(quick).getByRole('button', { name: 'Lưu' }));
  expect(within(quick).getByRole('alert')).toBeDefined();
  fireEvent.change(within(quick).getByLabelText('Tiêu đề'), {
    target: { value: 'Mua hoa' },
  });
  fireEvent.click(within(quick).getByRole('button', { name: 'Lưu' }));
  await screen.findByText('Đã thêm việc cần làm');
  expect(sent).toHaveBeenCalledWith({
    title: 'Mua hoa',
    done: false,
    due: '2026-12-04T09:00:00+07:00',
  });
  fireEvent.click(screen.getByRole('button', { name: 'Hoàn tác' }));
  await screen.findByText('Đã hoàn tác.');
  expect((await api.tasks()).some((x) => x.title === 'Mua hoa')).toBe(false);
});

test('quick create hands an appointment page its slot', async () => {
  await signIn();
  const quick = await quickCreate();
  fireEvent.change(within(quick).getByLabelText('Tiêu đề'), {
    target: { value: 'Tư vấn' },
  });
  fireEvent.click(within(quick).getByRole('tab', { name: 'Lịch hẹn' }));
  fireEvent.click(within(quick).getByRole('button', { name: 'Tiếp tục' }));
  const form = await screen.findByRole('dialog', { name: 'Tạo lịch hẹn' });
  expect(within(form).getByDisplayValue('Tư vấn')).toBeDefined();
  expect(within(form).getByDisplayValue('tu-van')).toBeDefined();
});

test('an event can be duplicated from its card', async () => {
  await signIn();
  fireEvent.click(
    await waitFor(() => {
      const node = document.querySelector(
        '[data-event="Duyệt thiết kế trang chủ"]',
      );
      expect(node).not.toBeNull();
      return node!;
    }),
  );
  fireEvent.click(await screen.findByRole('button', { name: 'Thêm thao tác' }));
  fireEvent.click(screen.getByRole('menuitem', { name: 'Nhân bản' }));
  const editor = await screen.findByRole('dialog', { name: 'Tạo sự kiện' });
  expect(within(editor).getByLabelText('Tiêu đề')).toHaveProperty(
    'value',
    'Duyệt thiết kế trang chủ',
  );
});

test('the avatar menu holds notices, settings and sign out', async () => {
  await signIn();
  fireEvent.click(
    screen.getByRole('button', { name: 'Tài khoản Nguyễn Minh An' }),
  );
  expect(screen.getAllByRole('menuitem').map((x) => x.textContent)).toEqual([
    expect.stringMatching(/^Thông báo/),
    'Cài đặt',
    'Đăng xuất',
  ]);
  fireEvent.click(screen.getByRole('menuitem', { name: 'Đăng xuất' }));
  expect(await screen.findByLabelText('Mật khẩu')).toBeDefined();
});

test('colleagues are listed as soon as "Tìm người" has focus', async () => {
  await signIn();
  const field = screen.getByRole('combobox', { name: 'Tìm người' });
  fireEvent.focus(field);
  expect(
    await screen.findByRole('option', { name: /Trần Thu Bình/ }),
  ).toBeDefined();
  fireEvent.blur(field);
  await waitFor(() =>
    expect(screen.queryByRole('option', { name: /Trần Thu Bình/ })).toBeNull(),
  );
});

test('the week is titled by its month, or both months it spans', async () => {
  await signIn();
  const title = () => screen.getByRole('heading', { level: 1 }).textContent;
  // 30/11 to 06/12.
  expect(title()).toBe('Th 11 – Th 12, 2026');
  fireEvent.keyDown(window, { key: 'j' });
  expect(title()).toBe('Tháng 12, 2026');
  for (let i = 0; i < 3; i++) fireEvent.keyDown(window, { key: 'j' });
  expect(title()).toBe('Th 12, 2026 – Th 1, 2027');
});

test('quick create preselects the primary calendar', async () => {
  await api.login('an@vietcalendar.test', 'matkhau123');
  // Listed after the others, as a name sort can leave it.
  const primary = await api.createCalendar({
    name: 'Lịch cá nhân',
    color: '#226844',
    orgDefault: 'busy',
  });
  await signIn();
  fireEvent.keyDown(window, { key: 'm' });
  fireEvent.click(
    await screen.findByRole('button', { name: 'Tạo sự kiện ngày 15/12/2026' }),
  );
  const dialog = screen.getByRole('dialog', { name: 'Tạo nhanh' });
  expect(
    (within(dialog).getByLabelText('Lịch') as HTMLSelectElement).value,
  ).toBe(primary.id);
});

test('the agenda marks lunar dates on mùng 1 and rằm only', async () => {
  await signIn();
  fireEvent.keyDown(window, { key: 'a' });
  const marks = await waitFor(() => {
    const found = [...document.querySelectorAll('.agenda h3 .lunar')];
    expect(found.length).toBeGreaterThan(0);
    return found;
  });
  // Others stay in the page for "Mọi ngày"; the stylesheet hides them.
  for (const mark of marks.filter((m) => m.classList.contains('key')))
    expect(mark.textContent!.trim()).toMatch(/^(ÂL 1\/\d+N?|15\/\d+N?)$/);
  expect(marks.some((m) => !m.classList.contains('key'))).toBe(true);
  expect(document.querySelector('.agenda')!.textContent).not.toContain(
    'âm lịch',
  );
});

test('the manual is a page of its own, without the calendar', async () => {
  window.history.pushState(null, '', '/help/tim-nguoi');
  await api.login('an@vietcalendar.test', 'matkhau123');
  render(<App api={api} />);
  const back = await screen.findByRole('button', { name: 'Lịch' });
  expect(document.querySelector('.topbar, .sidebar')).toBeNull();
  expect(document.querySelector('article')!.textContent).not.toContain('{');
  fireEvent.click(back);
  expect(document.querySelector('.sidebar')).not.toBeNull();
});
