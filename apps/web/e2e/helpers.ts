import { expect } from '@playwright/test';
import type { APIRequestContext, Locator, Page } from '@playwright/test';
import { randomUUID } from 'node:crypto';

export const NOW = new Date('2026-12-04T10:20:00+07:00');
const TZ = 'Asia/Ho_Chi_Minh';

async function post(request: APIRequestContext, path: string, data: unknown) {
  const response = await request.post(`/api/v1${path}`, { data });
  expect(response.ok(), `${path}: ${await response.text()}`).toBe(true);
  return response.json();
}

const timed = (date: string, from: string, to: string) => ({
  start: `${date}T${from}:00+07:00`,
  end: `${date}T${to}:00+07:00`,
  timezone: TZ,
});
const days = (startDate: string, endDate: string) => ({
  startDate,
  endDate,
  timezone: TZ,
});

/**
 * A throwaway account with its own events, so runs never disturb each other
 * or the seeded demo users.
 */
export async function demoAccount(page: Page) {
  const { request } = page;
  await post(request, '/auth/register', {
    name: 'Nguyễn Minh An',
    email: `e2e-${randomUUID()}@vietcalendar.local`,
    password: 'VietCalendarDemo',
  });
  const calendar = async (name: string, color: string) =>
    (await post(request, '/calendars', { name, color, orgDefault: 'none' }))
      .id as string;
  const work = await calendar('Công việc', '#2563eb');
  const home = await calendar('Gia đình', '#c2410c');
  const team = await calendar('Nhóm Sản phẩm', '#7c3aed');
  const add = (
    calendarId: string,
    title: string,
    when: object,
    extra: object = {},
  ) =>
    post(request, '/events', {
      calendarId,
      title,
      when,
      kind: 'event',
      busy: true,
      guests: [],
      resourceIds: [],
      reminders: [],
      ...extra,
    });
  await add(work, 'Họp giao ban', timed('2026-11-30', '09:00', '10:00'), {
    repeat: { rrule: 'FREQ=WEEKLY;BYDAY=MO,WE,FR' },
  });
  await add(work, 'Duyệt thiết kế', timed('2026-12-01', '10:00', '11:30'));
  await add(team, 'Lập kế hoạch quý', timed('2026-12-01', '14:00', '16:00'));
  await add(work, 'Gọi khách hàng Nhật', timed('2026-12-02', '14:00', '15:00'));
  await add(home, 'Ăn trưa với Chi', timed('2026-12-03', '12:00', '13:00'));
  await add(
    work,
    'Thời gian tập trung',
    timed('2026-12-04', '14:00', '17:00'),
    {
      kind: 'focus',
    },
  );
  await add(team, 'Demo sprint', timed('2026-12-04', '10:00', '11:00'));
  await add(home, 'Về quê Nam Định', days('2026-12-05', '2026-12-07'));
  await add(team, 'Hội thảo UX', days('2026-12-08', '2026-12-11'));
  await add(home, 'Cúng rằm', days('2026-11-23', '2026-11-24'), {
    repeat: { frequency: 'monthly', day: 15, leapMonth: 'both' },
  });
}

/** The header dropdown on wide screens; the drawer on phones. */
export async function pickView(page: Page, name: string) {
  const dropdown = page.getByRole('button', { name: /^Chế độ xem/ });
  await page.locator('.topbar').waitFor();
  if (await dropdown.isVisible()) {
    await dropdown.click();
    await page.getByRole('menuitemradio', { name }).click();
  } else {
    await page.getByRole('button', { name: 'Mở bảng lịch' }).click();
    await page.getByRole('radio', { name, exact: true }).click();
  }
}

/** The grid opens near the current time; tests aim at the morning. */
export async function scrollGrid(page: Page, hour = 7) {
  const grid = page.locator('.time-scroll');
  if (await grid.count())
    await grid.evaluate((el, top) => (el.scrollTop = top), hour * 48 - 10);
}

export async function open(page: Page, view: string) {
  await page.clock.setFixedTime(NOW);
  await page.goto('/');
  await pickView(page, view);
  await expect(page.locator('[aria-busy="false"]')).toBeVisible();
  await scrollGrid(page);
}

/** "Cài đặt" lives in the gear menu, or in the drawer on a phone. */
export async function openSettings(page: Page) {
  const gear = page.getByRole('button', { name: 'Cài đặt và công cụ' });
  await page.locator('.topbar').waitFor();
  if (await gear.isVisible()) {
    await gear.click();
    await page.getByRole('menuitem', { name: 'Cài đặt' }).click();
  } else {
    await page.getByRole('button', { name: 'Mở bảng lịch' }).click();
    await page.getByRole('button', { name: 'Cài đặt', exact: true }).click();
  }
}

export async function openTool(page: Page, name: string) {
  await page.getByRole('button', { name: 'Cài đặt và công cụ' }).click();
  await page.getByRole('menuitem', { name }).click();
}

export async function signIn(page: Page, view: string) {
  await demoAccount(page);
  await open(page, view);
}

export async function center(page: Page, selector: string) {
  // A save refetches and may swap the node between lookup and measurement.
  let box = null as Awaited<ReturnType<Locator['boundingBox']>>;
  await expect(async () => {
    box = await page.locator(selector).first().boundingBox();
    expect(box).not.toBeNull();
  }).toPass();
  const { x, y, width, height } = box!;
  return { x: x + width / 2, y: y + height / 2, box: box! };
}

export async function drag(
  page: Page,
  from: { x: number; y: number },
  to: { x: number; y: number },
) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 8 });
  await page.mouse.up();
}

/** Resolves once the reloaded occurrences are on screen; call before the action. */
export async function refetch(page: Page) {
  const response = await page.waitForResponse(
    (r) => r.url().includes('/api/v1/occurrences?') && r.ok(),
  );
  await response.finished();
  // The page's clock is faked, so wait from the test side for React to render.
  await new Promise((resolve) => setTimeout(resolve, 200));
}

/** The full editor, from the "+ Tạo" menu. */
export async function newEvent(page: Page) {
  await page.getByRole('button', { name: 'Tạo', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Sự kiện' }).click();
}

/** From the quick popover on to the full editor. */
export const moreOptions = (page: Page) =>
  page.getByRole('button', { name: 'Thêm tùy chọn' }).click();

/** From the event popover on to the editor. */
export const editPeeked = (page: Page) =>
  page.getByRole('button', { name: 'Sửa', exact: true }).click();
