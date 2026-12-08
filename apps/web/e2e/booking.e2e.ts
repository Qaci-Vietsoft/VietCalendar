import { newEvent } from './helpers';
import { devices, expect, test } from '@playwright/test';
import type { Browser, Page } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { account, invitePath, week } from './accounts';

// The server offers slots from its own clock, so public pages use real time.
const phone = {
  viewport: devices['Pixel 7'].viewport,
  isMobile: true,
  hasTouch: true,
  locale: 'vi-VN',
  timezoneId: 'Asia/Ho_Chi_Minh',
};

async function visitor(browser: Browser, path: string) {
  const context = await browser.newContext(phone);
  const page = await context.newPage();
  await page.goto(path);
  return page;
}
const day = (page: Page, index: number) =>
  page
    .getByRole('radiogroup', { name: 'Chọn ngày' })
    .getByRole('radio')
    .nth(index);
const time = (page: Page, index: number) =>
  page
    .getByRole('radiogroup', { name: 'Chọn giờ' })
    .getByRole('radio')
    .nth(index);
const fill = async (page: Page, email: string) => {
  await page.getByLabel('Họ và tên').fill('Khách Đặt Lịch');
  await page.getByLabel('Email').fill(email);
  await page.getByRole('button', { name: 'Xác nhận đặt lịch' }).click();
};

test('a guest books, reschedules and cancels from the mailed link', async ({
  browser,
}) => {
  const host = await account(browser, 'Chủ Hẹn');
  const slug = `tu-van-${randomUUID().slice(0, 8)}`;
  const email = `${slug}@example.com`;

  // The host publishes a schedule.
  await week(host.page);
  await host.page.getByRole('button', { name: 'Lịch hẹn' }).click();
  await host.page.getByRole('button', { name: 'Tạo lịch hẹn' }).click();
  await host.page.getByLabel('Tên lịch hẹn').fill('Tư vấn ban đầu');
  await host.page.getByLabel('Đường dẫn công khai').fill(slug);
  await host.page.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(host.page.getByText(`/book/${slug}`)).toBeVisible();

  const guest = await visitor(browser, `/book/${slug}`);
  const rival = await visitor(browser, `/book/${slug}`);
  // Pick the second available day so late-afternoon runs still have >= 4 slots.
  await day(guest, 1).click();
  await day(rival, 1).click();
  const first = await time(guest, 0).innerText();
  await time(rival, 0).click();
  await time(guest, 0).click();
  await fill(guest, email);
  await expect(
    guest.getByRole('heading', { name: 'Đã đặt lịch' }),
  ).toBeVisible();

  // A competing visitor who saw the same time is refused and offered others.
  await fill(rival, `rival-${email}`);
  await expect(rival.getByRole('alert')).toContainText('không còn trống');
  await expect(time(rival, 0)).not.toHaveText(first);

  const link = await invitePath(guest, email, 'bookings');
  await guest.goto(link);
  const when = guest.getByLabel('Thời gian');
  await expect(guest.getByText('Đã xác nhận')).toBeVisible();
  await expect(when).toContainText(`${first}–`);

  await guest.getByRole('button', { name: 'Đổi giờ' }).click();
  await day(guest, 1).click();
  const next = await time(guest, 3).innerText();
  await time(guest, 3).click();
  await guest.getByRole('button', { name: /^Đổi sang/ }).click();
  await expect(guest.getByText('Đã đổi giờ hẹn.')).toBeVisible();
  await guest.reload();
  await expect(when).toContainText(`${next}–`);
  // The old time is open to others again.
  await rival.reload();
  await day(rival, 1).click();
  await expect(time(rival, 0)).toHaveText(first);

  guest.on('dialog', (dialog) => void dialog.accept());
  await guest.getByRole('button', { name: 'Hủy lịch hẹn' }).click();
  await expect(guest.getByText('Đã hủy')).toBeVisible();
  await guest.reload();
  await expect(guest.getByText('Đã hủy')).toBeVisible();
  await expect(guest.getByRole('button', { name: 'Đổi giờ' })).toHaveCount(0);

  await Promise.all(
    [host.context, guest.context(), rival.context()].map((c) => c.close()),
  );
});

test('a taken room is flagged and the refused event keeps its form', async ({
  browser,
}) => {
  const holder = await account(browser, 'Giữ Phòng');
  const other = await account(browser, 'Đặt Phòng');
  // A random day keeps repeated runs from meeting each other's bookings.
  const day = new Date(Date.UTC(2031, 0, 1 + Math.floor(Math.random() * 3000)))
    .toISOString()
    .slice(0, 10);
  const shown = day.split('-').reverse().join('/');
  const held = await holder.page.request.post('/api/v1/events', {
    data: {
      calendarId: holder.primary.id,
      title: 'Giữ phòng',
      when: {
        start: `${day}T09:00:00+07:00`,
        end: `${day}T10:00:00+07:00`,
        timezone: 'Asia/Ho_Chi_Minh',
      },
      kind: 'event',
      busy: true,
      guests: [],
      resourceIds: ['room-sen'],
      reminders: [],
    },
  });
  expect(held.ok(), await held.text()).toBe(true);

  const page = other.page;
  await week(page);
  await newEvent(page);
  await page.getByLabel('Tiêu đề').fill('Phỏng vấn');
  await page.getByLabel('Bắt đầu', { exact: true }).fill(shown);
  await page.getByRole('button', { name: 'Đặt phòng, thiết bị' }).click();
  const room = page.getByRole('checkbox', { name: 'Phòng Sen', exact: true });
  await expect(page.getByRole('dialog').getByText('Đã đặt')).toBeVisible();
  await room.check();
  await expect(page.getByRole('alert')).toContainText('Phòng Sen');
  await page.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(page.getByText('Chọn giờ hoặc phòng khác')).toBeVisible();
  await expect(page.getByLabel('Tiêu đề')).toHaveValue('Phỏng vấn');

  // Back to back with the other booking is allowed.
  await page.getByLabel('Giờ Bắt đầu').fill('10:00');
  await page.getByLabel('Giờ Kết thúc').fill('11:00');
  await page.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await Promise.all([holder.context, other.context].map((c) => c.close()));
});
