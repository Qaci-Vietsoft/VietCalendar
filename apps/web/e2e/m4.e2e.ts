import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';
import { readFile } from 'node:fs/promises';
import { account, week } from './accounts';

const TZ = 'Asia/Ho_Chi_Minh';
const base = (calendarId: string, title: string, when: object) => ({
  calendarId,
  title,
  when,
  kind: 'event',
  busy: true,
  guests: [],
  resourceIds: [] as string[],
  reminders: [],
});
const timed = (date: string, from: string, to: string) => ({
  start: `${date}T${from}:00+07:00`,
  end: `${date}T${to}:00+07:00`,
  timezone: TZ,
});
async function post(page: Page, path: string, data: unknown) {
  const response = await page.request.post(`/api/v1${path}`, { data });
  expect(response.ok(), `${path}: ${await response.text()}`).toBe(true);
  return response.json();
}
/** What a calendar shows over a year, comparable across calendars. */
async function contents(page: Page, calendarId: string) {
  const response = await page.request.get(
    `/api/v1/occurrences?start=2026-12-01T00:00:00Z&end=2027-11-30T00:00:00Z&calendarIds=${calendarId}`,
  );
  const list = (await response.json()) as {
    title: string;
    when: { start?: string; startDate?: string };
  }[];
  return list
    .map(
      (o) =>
        `${o.title} ${o.when.startDate ?? new Date(o.when.start!).toISOString()}`,
    )
    .sort();
}

test('exports a calendar and imports it back without duplicates', async ({
  browser,
}) => {
  const me = await account(browser, 'Xuất Nhập');
  const { page } = me;
  const source = me.primary.id;
  await post(page, '/events', {
    ...base(source, 'Họp tuần, phòng 3', timed('2026-12-07', '09:00', '10:00')),
    repeat: { rrule: 'FREQ=WEEKLY;COUNT=4' },
  });
  await post(page, '/events', {
    ...base(source, 'Giỗ ông', {
      startDate: '2026-12-18',
      endDate: '2026-12-19',
      timezone: TZ,
    }),
    repeat: {
      frequency: 'yearly',
      day: 10,
      month: 11,
      leapMonth: 'regular',
    },
  });
  await post(
    page,
    '/events',
    base(source, 'Khám răng', timed('2026-12-09', '15:00', '16:00')),
  );
  const target = (
    await post(page, '/calendars', {
      name: 'Bản sao',
      color: '#2563eb',
      orgDefault: 'none',
    })
  ).id as string;

  await week(page);
  await page.getByRole('button', { name: 'Nhập / xuất .ics' }).click();
  await page.getByLabel('Xuất từ lịch').selectOption(source);
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Tải tệp .ics' }).click();
  const file = await (await download).path();
  const text = await readFile(file, 'utf8');
  expect(text).toContain('BEGIN:VCALENDAR');
  expect(text).toContain('X-VIETCALENDAR-LUNAR');

  await page.getByLabel('Nhập vào lịch').selectOption(target);
  const choose = page.getByLabel('Chọn tệp .ics');
  await choose.setInputFiles(file);
  await expect(page.getByRole('status')).toContainText(
    'Đã thêm 3 sự kiện, bỏ qua 0',
  );
  const original = await contents(page, source);
  expect(original.length).toBeGreaterThanOrEqual(6);
  expect(await contents(page, target)).toEqual(original);

  await choose.setInputFiles(file);
  await expect(page.getByRole('status')).toContainText(
    'Đã thêm 0 sự kiện, bỏ qua 3',
  );
  await choose.setInputFiles({
    name: 'hong.ics',
    mimeType: 'text/calendar',
    buffer: Buffer.from('không phải lịch'),
  });
  await expect(page.getByRole('alert')).toContainText('Không nhập được tệp');
  await me.context.close();
});

test('a due task reminder raises an alert and lands in the inbox', async ({
  browser,
}) => {
  test.setTimeout(90_000);
  const me = await account(browser, 'Nhắc Việc');
  const { page } = me;
  await week(page);
  await page.getByRole('button', { name: 'Việc cần làm' }).first().click();
  await page.getByLabel('Việc mới').fill('Gọi cho mẹ');
  await page.getByRole('button', { name: '+ Hạn và nhắc việc' }).click();
  // The server's clock decides, so ask for a moment that has surely passed.
  await page.getByLabel('Nhắc lúc', { exact: true }).fill('01/01/2026');
  await page.getByLabel('Giờ Nhắc lúc').fill('08:00');
  await page.getByRole('button', { name: 'Thêm việc', exact: true }).click();
  await expect(page.getByText('Gọi cho mẹ')).toBeVisible();
  await page.getByRole('button', { name: 'Đóng' }).click();

  const alert = page.getByRole('alert').filter({ hasText: 'Gọi cho mẹ' });
  await expect(alert).toBeVisible({ timeout: 60_000 });
  await page.getByRole('button', { name: 'Thông báo: 1 chưa đọc' }).click();
  await expect(page.getByRole('dialog')).toContainText('Nhắc việc: Gọi cho mẹ');
  await page.getByRole('button', { name: 'Đánh dấu tất cả đã đọc' }).click();
  await page.getByRole('button', { name: 'Đóng' }).click();
  await expect(
    page.getByRole('button', { name: 'Thông báo', exact: true }),
  ).toBeVisible();
  await expect(alert).toHaveCount(0);
  await me.context.close();
});

test('the room check covers every date of a series', async ({ browser }) => {
  const holder = await account(browser, 'Giữ Một Buổi');
  const other = await account(browser, 'Đặt Cả Chuỗi');
  // A random Monday keeps repeated runs from meeting each other's bookings.
  const monday = new Date(
    Date.UTC(2040, 0, 2 + 7 * Math.floor(Math.random() * 900)),
  );
  const day = (weeks: number) =>
    new Date(monday.getTime() + weeks * 7 * 86_400_000)
      .toISOString()
      .slice(0, 10);
  const shown = (iso: string) => iso.split('-').reverse().join('/');
  await post(holder.page, '/events', {
    ...base(holder.primary.id, 'Giữ phòng', timed(day(2), '09:00', '10:00')),
    resourceIds: ['room-sen'],
  });

  const page = other.page;
  await week(page);
  await page.getByRole('button', { name: 'Tạo sự kiện', exact: true }).click();
  await page.getByLabel('Tiêu đề').fill('Lớp học');
  await page.getByLabel('Bắt đầu', { exact: true }).fill(shown(day(0)));
  await page.getByRole('button', { name: 'Đặt phòng, thiết bị' }).click();
  await page.getByRole('checkbox', { name: 'Phòng Sen', exact: true }).check();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await page.getByLabel('Lặp lại').selectOption('weekly');
  await expect(
    page.getByRole('alert').filter({ hasText: '366 ngày' }),
  ).toBeVisible();
  await page.getByLabel(/Đến ngày/).fill(shown(day(3)));
  await expect(page.getByRole('alert')).toHaveText(
    `Đã có người đặt Phòng Sen (bận 1/4 lần, từ ${shown(day(2))}) trong giờ này.`,
  );
  await Promise.all([holder.context.close(), other.context.close()]);
});
