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
    expect(document.querySelector('.calendar-row')).not.toBeNull(),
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
    <>{markdown('# A\n\n- **b** <img>\n\n| c |\n| --- |\n| `D` |')}</>,
  );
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
    screen.getByRole('heading', { name: /xem lịch đồng nghiệp/ }),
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
