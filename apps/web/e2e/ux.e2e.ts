import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';
import { center, drag, refetch, signIn } from './helpers';

const HOUR = 48;
const heading = (page: Page) => page.getByRole('heading', { level: 1 });
const popover = (page: Page, name: string) =>
  page.getByRole('dialog', { name });

async function calendarId(page: Page, name: string) {
  const list = (await (await page.request.get('/api/v1/calendars')).json()) as {
    id: string;
    name: string;
  }[];
  return list.find((c) => c.name === name)!.id;
}

/** Presses on Thursday 08:00, which is free. */
async function thursday(page: Page) {
  const box = (await page
    .locator('.day-col[data-date="2026-12-03"]')
    .boundingBox())!;
  await page.mouse.click(box.x + box.width / 2, box.y + 8 * HOUR + 2);
}

test('the "+ Tạo" menu and the calendar list are in view', async ({ page }) => {
  await page.setViewportSize({ width: 1366, height: 768 });
  await signIn(page, 'Tuần');
  await expect(
    page.getByRole('checkbox', { name: 'Nhóm Sản phẩm' }),
  ).toBeInViewport({ ratio: 1 });
  await page.getByRole('button', { name: 'Tạo', exact: true }).click();
  await expect(page.getByRole('menuitem')).toHaveText([
    'Sự kiện',
    'Việc cần làm',
    'Lịch hẹn',
    'Vắng mặt',
    'Giờ tập trung',
    'Tìm giờ chung',
  ]);
  await page.getByRole('menuitem', { name: 'Giờ tập trung' }).click();
  await expect(page.getByLabel('Tiêu đề')).toHaveValue('Tập trung');
});

test('quick create: click a slot, type, press Enter', async ({ page }) => {
  await signIn(page, 'Tuần');
  await thursday(page);
  const quick = popover(page, 'Tạo nhanh');
  await expect(quick).toContainText('Thứ Năm, 3 tháng 12');
  await expect(quick.getByLabel('Tiêu đề')).toBeFocused();
  await page.keyboard.type('Gặp nhà cung cấp');
  await page.keyboard.press('Enter');
  await expect(quick).toHaveCount(0);
  await expect(
    page.locator('[data-event="Gặp nhà cung cấp"]'),
  ).toHaveAccessibleName(/03\/12\/2026, 08:00–08:30/);

  // The title carries over to the full editor; Escape drops the draft.
  await page
    .locator('.cell, .day-col[data-date="2026-12-02"]')
    .first()
    .click({
      position: { x: 20, y: 8 * HOUR + 2 },
    });
  await page.keyboard.type('Nháp');
  await page.getByRole('button', { name: 'Thêm tùy chọn' }).click();
  await expect(popover(page, 'Tạo sự kiện').getByLabel('Tiêu đề')).toHaveValue(
    'Nháp',
  );
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('event popover shows details and deletes with undo', async ({ page }) => {
  await signIn(page, 'Tuần');
  const event = page.locator('[data-event="Duyệt thiết kế"]');
  await event.click();
  const peek = popover(page, 'Chi tiết sự kiện');
  await expect(peek).toContainText('Công việc');
  await expect(peek).toContainText('âm lịch');
  await peek.getByRole('button', { name: 'Xóa' }).click();
  await expect(event).toHaveCount(0);
  await page.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(event).toBeVisible();

  // Left alone, the delete is stored when the window closes.
  await event.click();
  await peek.getByRole('button', { name: 'Xóa' }).click();
  const gone = page.waitForResponse(
    (r) => r.request().method() === 'DELETE' && r.ok(),
    { timeout: 15_000 },
  );
  await page.keyboard.press('Escape');
  await gone;
  await page.reload();
  await expect(page.locator('[data-event="Demo sprint"]')).toBeVisible();
  await expect(event).toHaveCount(0);
});

test('a delete still waiting for undo survives a reload', async ({ page }) => {
  await signIn(page, 'Tuần');
  await page.locator('[data-event="Duyệt thiết kế"]').click();
  await page.getByRole('button', { name: 'Xóa' }).click();
  await page.reload();
  // A keepalive request of a closing page is only visible by its effect.
  await expect
    .poll(
      async () =>
        (
          await page.request.get(
            '/api/v1/occurrences?start=2026-11-30T00:00:00Z&end=2026-12-07T00:00:00Z&calendarIds=' +
              (await calendarId(page, 'Công việc')),
          )
        ).text(),
      { timeout: 4000 },
    )
    .not.toContain('Duyệt thiết kế');
});

test('a drag and a resize can be undone', async ({ page }) => {
  await signIn(page, 'Tuần');
  const event = page.locator('[data-event="Duyệt thiết kế"]');
  const undo = page.getByRole('button', { name: 'Hoàn tác' });
  for (const target of [
    '[data-event="Duyệt thiết kế"]',
    '[data-resize="Duyệt thiết kế"]',
  ]) {
    const from = await center(page, target);
    const moved = refetch(page);
    await drag(page, from, { x: from.x, y: from.y + HOUR });
    await moved;
    await expect(event).not.toHaveAccessibleName(/10:00–11:30/);
    const reverted = refetch(page);
    await undo.click();
    await reverted;
    await expect(event).toHaveAccessibleName(/01\/12\/2026, 10:00–11:30/);
  }
  await page.reload();
  await expect(event).toHaveAccessibleName(/01\/12\/2026, 10:00–11:30/);
});

test('single-key shortcuts', async ({ page }) => {
  await signIn(page, 'Tuần');
  for (const [key, title] of [
    ['m', 'Tháng 12, 2026'],
    ['n', 'Tháng 1, 2027'],
    ['p', 'Tháng 12, 2026'],
    ['j', 'Tháng 1, 2027'],
    ['k', 'Tháng 12, 2026'],
    ['d', 'Thứ Sáu, 04/12/2026'],
    ['w', 'Th 11 – Th 12, 2026'],
    ['y', 'Năm 2026'],
    ['a', '04/12 – 02/01/2027'],
  ] as const) {
    await page.keyboard.press(key);
    await expect(heading(page)).toHaveText(title);
  }
  await page.keyboard.press('j');
  await page.keyboard.press('t');
  await expect(heading(page)).toHaveText('04/12 – 02/01/2027');
  for (const [key, name] of [
    ['c', 'Tạo sự kiện'],
    ['/', 'Tìm kiếm'],
    ['?', 'Phím tắt'],
  ] as const) {
    await page.keyboard.press(key);
    await expect(popover(page, name)).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
  }
});

test('a phone has one header, views in the drawer and a + @mobile', async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 780 });
  await signIn(page, 'Lịch biểu');
  expect((await page.locator('.topbar').boundingBox())!.height).toBe(56);
  await expect(page.locator('.fab')).toBeInViewport({ ratio: 1 });
  await page.getByRole('button', { name: 'Mở bảng lịch' }).click();
  for (const view of await page.getByRole('radio').all()) {
    await expect(view).toBeInViewport({ ratio: 0.99 });
    expect(await view.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(
      true,
    );
  }
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(390);
});
