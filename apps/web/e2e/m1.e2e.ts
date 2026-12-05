import { expect, test } from '@playwright/test';
import type { Browser, Page } from '@playwright/test';
import { NOW, editPeeked, moreOptions, signIn } from './helpers';

const password = 'VietCalendarDemo';
const WEEKDAYS = ['T2', 'T3', 'T4', 'T5', 'T6', 'T7', 'CN'];
const prev = (page: Page) =>
  page.getByRole('button', { name: 'Trước', exact: true }).first();
const on = (page: Page, date: string, title: string) =>
  page.locator(`[data-date="${date}"] [data-event="${title}"]`);

test('New York series displays in Vietnam time across both DST changes', async ({
  page,
}) => {
  await signIn(page, 'Tháng');
  await page
    .getByRole('button', { name: 'Tạo sự kiện ngày 15/12/2026' })
    .click();
  await moreOptions(page);
  await page.getByLabel('Tiêu đề').fill('DST New York');
  await page.getByLabel('Bắt đầu', { exact: true }).fill('07/03/2026');
  await page.getByLabel('Kết thúc', { exact: true }).fill('07/03/2026');
  await page.getByLabel('Giờ Bắt đầu').fill('09:00');
  await page.getByLabel('Giờ Kết thúc').fill('10:00');
  await page.getByRole('button', { name: 'Đổi múi giờ' }).click();
  await page
    .getByRole('combobox', { name: 'Múi giờ', exact: true })
    .selectOption('America/New_York');
  await page.getByLabel('Lặp lại').selectOption('daily');
  await page.getByRole('button', { name: 'Lưu' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  const shows = (date: string, time: string) =>
    expect(on(page, date, 'DST New York')).toHaveAccessibleName(
      new RegExp(time),
    );
  // Autumn: EDT (UTC−4) ends on 01/11/2026.
  await prev(page).click();
  await shows('2026-10-31', '20:00–21:00');
  await shows('2026-11-01', '21:00–22:00');
  // Spring: EDT starts on 08/03/2026.
  for (let i = 0; i < 8; i++) await prev(page).click();
  await shows('2026-03-07', '21:00–22:00');
  await shows('2026-03-08', '20:00–21:00');

  // The editor keeps the wall time in the event's own zone.
  await on(page, '2026-03-08', 'DST New York').click();
  await editPeeked(page);
  await expect(page.getByLabel('Giờ Bắt đầu')).toHaveValue('09:00');
  await expect(
    page.getByRole('combobox', { name: 'Múi giờ', exact: true }),
  ).toHaveValue('America/New_York');
});

test('a New York evening lands on the next day in Vietnam', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  const calendars = await (await page.request.get('/api/v1/calendars')).json();
  const response = await page.request.post('/api/v1/events', {
    data: {
      calendarId: calendars.find(
        (c: { name: string }) => c.name === 'Công việc',
      ).id,
      title: 'NY evening',
      when: {
        start: '2026-12-01T20:00:00-05:00',
        end: '2026-12-01T21:00:00-05:00',
        timezone: 'America/New_York',
      },
      kind: 'event',
      busy: true,
      guests: [],
      resourceIds: [],
      reminders: [],
    },
  });
  expect(response.status()).toBe(200);
  await page.reload();
  await expect(on(page, '2026-12-02', 'NY evening')).toHaveAccessibleName(
    'NY evening, 02/12/2026, 08:00–09:00',
  );
});

test('Monday-first weeks and dd/mm/yyyy dates', async ({ page }) => {
  await signIn(page, 'Tháng');
  await expect(page.locator('.month-grid [role="columnheader"]')).toHaveText(
    WEEKDAYS,
  );
  await expect(page.locator('.month-grid [data-date]').first()).toHaveAttribute(
    'data-date',
    '2026-11-30',
  );
  await expect(page.getByLabel('Thứ Sáu 04/12/2026')).toBeVisible();

  await page.getByRole('tab', { name: 'Tuần' }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(
    '30/11 – 06/12/2026',
  );
  await expect(page.locator('.head-day button > span:first-child')).toHaveText(
    WEEKDAYS,
  );

  await page.getByRole('tab', { name: 'Ngày' }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(
    /04\/12\/2026$/,
  );

  await page.getByRole('tab', { name: 'Tháng' }).click();
  await page
    .getByRole('button', { name: 'Tạo sự kiện ngày 15/12/2026' })
    .click();
  await moreOptions(page);
  const start = page.getByLabel('Bắt đầu', { exact: true });
  await expect(start).toHaveValue('15/12/2026');
  // A month-first date is rejected rather than silently swapped.
  await start.fill('12/31/2026');
  await expect(start).toHaveAttribute('aria-invalid', 'true');
});

test('light, dark and system themes apply and persist', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await signIn(page, 'Tháng');
  const html = page.locator('html');
  const background = () =>
    page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const choose = async (name: string) => {
    await page.getByRole('button', { name: 'Cài đặt' }).click();
    const saved = page.waitForResponse(
      (r) => r.url().endsWith('/me/settings') && r.request().method() === 'PUT',
    );
    await page.getByRole('radio', { name }).click();
    expect((await saved).status()).toBe(200);
    await page.getByRole('button', { name: 'Đóng' }).click();
  };

  await choose('Tối');
  await expect(html).toHaveAttribute('data-theme', 'dark');
  await page.reload();
  await expect(html).toHaveAttribute('data-theme', 'dark');
  await expect.poll(background).toBe('rgb(17, 21, 19)');

  await page.emulateMedia({ colorScheme: 'dark' });
  await choose('Sáng');
  await page.reload();
  await expect(html).toHaveAttribute('data-theme', 'light');
  await expect.poll(background).toBe('rgb(247, 244, 238)');

  await choose('Theo hệ thống');
  await expect(html).toHaveAttribute('data-theme', 'dark');
  await page.emulateMedia({ colorScheme: 'light' });
  await expect(html).toHaveAttribute('data-theme', 'light');
});

async function account(
  browser: Browser,
  baseURL: string | undefined,
  email: string,
) {
  const context = await browser.newContext({
    baseURL,
    locale: 'vi-VN',
    timezoneId: 'Asia/Ho_Chi_Minh',
  });
  const login = await context.request.post('/api/v1/auth/login', {
    data: { email, password },
  });
  expect(login.status()).toBe(200);
  return context;
}

test('sharing with a person and a group, and denied reads', async ({
  page,
  browser,
  baseURL,
}) => {
  await signIn(page, 'Tháng');
  const calendars = await (await page.request.get('/api/v1/calendars')).json();
  const id = calendars.find((c: { name: string }) => c.name === 'Công việc').id;
  const name = `Chia sẻ ${id}`;
  await page.request.put(`/api/v1/calendars/${id}`, {
    data: { name, color: '#2563eb', orgDefault: 'none' },
  });
  const read = `/api/v1/occurrences?calendarIds=${id}&start=2026-12-01T00:00:00Z&end=2026-12-08T00:00:00Z`;
  // admin is shared with as a person, linh only through the group.
  const admin = await account(browser, baseURL, 'admin@vietcalendar.local');
  const linh = await account(browser, baseURL, 'linh@vietcalendar.local');
  for (const other of [admin, linh])
    expect((await other.request.get(read)).status()).toBe(404);

  await page.reload();
  const edit = page.getByRole('button', { name: `Sửa và chia sẻ “${name}”` });
  await edit.click();
  const add = page.getByLabel('Thêm người hoặc nhóm');
  await expect(add.locator('option[value="user:admin"]')).toHaveCount(1);
  await add.selectOption('user:admin');
  await add.selectOption('group:colleagues');
  await page.getByRole('button', { name: 'Lưu' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  for (const context of [admin, linh]) {
    const response = await context.request.get(read);
    expect(response.status()).toBe(200);
    const events = await response.json();
    const meeting = events.find(
      (e: { title: string }) => e.title === 'Họp giao ban',
    );
    expect(meeting).toBeTruthy();
    const other = await context.newPage();
    await other.clock.setFixedTime(NOW);
    await other.goto('/');
    await other.getByRole('tab', { name: 'Tuần' }).click();
    // Shared calendars are named by owner and start switched off.
    await other
      .getByRole('checkbox', { name: `${name} · Nguyễn Minh An` })
      .check();
    // The seeded accounts may own like-named events; open the shared one.
    await other
      .getByRole('button', {
        name: 'Họp giao ban, 30/11/2026, 09:00–10:00',
      })
      .first()
      .click();
    await expect(
      other.getByText('Bạn chỉ có quyền xem lịch này.'),
    ).toBeVisible();
    await expect(other.getByRole('button', { name: 'Lưu' })).toHaveCount(0);
    const write = await context.request.delete(
      `/api/v1/events/${meeting.eventId}?scope=all`,
    );
    expect(write.status()).toBe(403);
    expect(
      (await context.request.get(`/api/v1/calendars/${id}/acl`)).status(),
    ).toBe(403);
  }

  const outsider = await browser.newContext({ baseURL });
  expect((await outsider.request.get(read)).status()).toBe(401);
  await outsider.request.post('/api/v1/auth/register', {
    data: {
      name: 'Outside',
      email: `outside-${Date.now()}@example.test`,
      password,
    },
  });
  expect((await outsider.request.get(read)).status()).toBe(404);
  expect(
    (await outsider.request.get(`/api/v1/calendars/${id}/acl`)).status(),
  ).toBe(404);

  // Removing the grants in the UI takes effect on the next request.
  await edit.click();
  await page
    .getByRole('button', { name: /^Bỏ quyền của/ })
    .first()
    .click();
  await page
    .getByRole('button', { name: /^Bỏ quyền của/ })
    .first()
    .click();
  await page.getByRole('button', { name: 'Lưu' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  for (const context of [admin, linh])
    expect((await context.request.get(read)).status()).toBe(404);

  for (const context of [admin, linh, outsider]) await context.close();
  expect((await page.request.delete(`/api/v1/calendars/${id}`)).status()).toBe(
    204,
  );
});

/** Nothing may be wider than the phone or sit off its edges. */
async function fits(page: Page, selector: string) {
  const { width } = page.viewportSize()!;
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(width);
  for (const element of await page
    .locator(selector)
    .filter({ visible: true })
    .all()) {
    const box = (await element.boundingBox())!;
    expect(box.x, selector).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width, selector).toBeLessThanOrEqual(width + 0.5);
  }
}

test('month, week and editor on a phone @mobile', async ({ page }, info) => {
  const shot = (name: string) =>
    page.screenshot({ path: info.outputPath(`${name}.png`) });
  await signIn(page, 'Tháng');
  await expect(page.locator('.month-grid [role="columnheader"]')).toHaveText(
    WEEKDAYS,
  );
  await expect(page.locator('.month-grid [data-date]')).toHaveCount(42);
  await fits(page, '.month-grid [data-date], .topbar button, .fab');
  await shot('month');

  await page.getByRole('tab', { name: 'Tuần' }).click();
  await expect(page.locator('.day-col')).toHaveCount(7);
  await fits(page, '.day-col, .head-day, .topbar button, .fab');
  await shot('week');

  await page.locator('.fab').tap();
  await shot('quick');
  await page.getByRole('button', { name: 'Thêm tùy chọn' }).tap();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toBeVisible();
  await expect(page.getByLabel('Bắt đầu', { exact: true })).toHaveValue(
    '04/12/2026',
  );
  await fits(
    page,
    '[role="dialog"], [role="dialog"] input, [role="dialog"] select',
  );
  const save = page.getByRole('button', { name: 'Lưu' });
  await expect(save).toBeInViewport({ ratio: 1 });
  await shot('editor');
  await page.getByLabel('Tiêu đề').fill('Trên điện thoại');
  await page.getByLabel('Giờ Bắt đầu').fill('19:00');
  await page.getByLabel('Giờ Kết thúc').fill('20:00');
  await save.tap();
  await expect(dialog).toHaveCount(0);
  const event = on(page, '2026-12-04', 'Trên điện thoại');
  await expect(event).toHaveAccessibleName(/04\/12\/2026, 19:00–20:00/);
  // The lower part of the block is covered by the bug below.
  await event.tap({ position: { x: 20, y: 8 } });
  await page.getByRole('button', { name: 'Sửa', exact: true }).tap();
  await expect(page.getByLabel('Tiêu đề')).toHaveValue('Trên điện thoại');
});

// qa/m1-report.md, B1.
test('tapping low on a one-hour event opens it @mobile', async ({ page }) => {
  await signIn(page, 'Tuần');
  const event = page.locator('[data-event="Demo sprint"]');
  const box = (await event.boundingBox())!;
  await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height * 0.75);
  await expect(page.getByRole('dialog')).toBeVisible({ timeout: 2000 });
});

// qa/m1-report.md, B2.
test('a second move right after the first is kept', async ({ page }) => {
  await signIn(page, 'Tuần');
  // A slow refetch makes the window deterministic.
  await page.route('**/api/v1/occurrences?**', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 3000));
    await route.continue();
  });
  const event = page.locator('[data-event="Duyệt thiết kế"]');
  const nudge = async () => {
    await event.focus();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
  };
  await nudge();
  await expect(page.getByText('Đã cập nhật')).toBeVisible();
  const second = page.waitForResponse((r) =>
    r.url().includes('/api/v1/events/'),
  );
  await nudge();
  expect((await second).status()).toBe(200);
});
