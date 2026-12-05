import { openSettings } from './helpers';
import { devices, expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';
import { account, week } from './accounts';

test.use({ serviceWorkers: 'allow' });

const event = (calendarId: string, title: string) => ({
  calendarId,
  title,
  when: {
    start: '2026-12-03T09:00:00+07:00',
    end: '2026-12-03T10:00:00+07:00',
    timezone: 'Asia/Ho_Chi_Minh',
  },
  kind: 'event',
  busy: true,
  guests: [],
  resourceIds: [],
  reminders: [],
});

/** Waits until the shell is cached and the worker serves this page. */
const controlled = (page: Page) =>
  page.waitForFunction(() => !!navigator.serviceWorker.controller);

const saved = (page: Page) =>
  page.evaluate(
    () =>
      new Promise<string[]>((resolve) => {
        const open = indexedDB.open('vietcalendar');
        open.onsuccess = () => {
          const keys = open.result
            .transaction('data')
            .objectStore('data')
            .getAllKeys();
          keys.onsuccess = () => resolve(keys.result.map(String));
        };
      }),
  );

for (const [name, use] of [
  ['desktop', {}],
  ['phone', { ...devices['Pixel 7'], defaultBrowserType: undefined }],
] as const)
  test(`reopens a cached week offline and erases it on logout (${name})`, async ({
    browser,
    baseURL,
  }) => {
    const me = await account(browser, 'Ngoại Tuyến', {
      ...use,
      baseURL,
      serviceWorkers: 'allow',
    });
    const created = await me.page.request.post('/api/v1/events', {
      data: event(me.primary.id, 'Họp trên tàu'),
    });
    expect(created.ok(), await created.text()).toBe(true);
    const { page, context } = me;
    const meeting = page.locator('[data-event="Họp trên tàu"]');
    const banner = page.getByText(/Đang ngoại tuyến · dữ liệu lưu lúc/);

    await week(page);
    await controlled(page);
    await expect(meeting).toBeVisible();
    await expect
      .poll(async () => (await saved(page)).join())
      .toContain('/occurrences');

    await context.setOffline(true);
    await page.reload();
    await expect(banner).toBeVisible();
    await expect(meeting).toBeVisible();
    await meeting.click();
    await expect(page.getByRole('dialog')).toContainText('chỉ xem');
    await expect(page.getByRole('dialog').getByRole('textbox')).toHaveCount(0);
    await page.getByRole('button', { name: 'Đóng' }).click();

    // Back online the banner leaves and editing returns.
    await context.setOffline(false);
    await expect(banner).toHaveCount(0);
    await meeting.click();
    await page.getByRole('button', { name: 'Sửa', exact: true }).click();
    await expect(page.getByLabel('Tiêu đề')).toBeEditable();
    await page.getByRole('button', { name: 'Đóng' }).click();

    await openSettings(page);
    await page.getByRole('button', { name: 'Đăng xuất' }).click();
    await expect(page.getByLabel('Mật khẩu')).toBeVisible();
    expect(await saved(page)).toEqual([]);
    await context.setOffline(true);
    await page.reload();
    await expect(page.getByLabel('Mật khẩu')).toBeVisible();
    await expect(meeting).toHaveCount(0);
    await context.close();
  });

test('switching account leaves nothing of the previous one', async ({
  browser,
  baseURL,
}) => {
  const first = await account(browser, 'Người Một', {
    baseURL,
    serviceWorkers: 'allow',
  });
  const second = await account(browser, 'Người Hai', { baseURL });
  await first.page.request.post('/api/v1/events', {
    data: event(first.primary.id, 'Chuyện riêng'),
  });
  const { page, context } = first;
  await week(page);
  await controlled(page);
  await expect(page.locator('[data-event="Chuyện riêng"]')).toBeVisible();

  // The session changes underneath, as when another person signs in.
  await context.clearCookies();
  await context.addCookies(await second.context.cookies());
  await page.reload();
  await expect(page.locator('[aria-busy="false"]')).toBeVisible();
  await context.setOffline(true);
  await page.reload();
  await expect(page.getByText(/Đang ngoại tuyến/)).toBeVisible();
  await expect(page.locator('[data-event="Chuyện riêng"]')).toHaveCount(0);
  await Promise.all([context.close(), second.context.close()]);
});
