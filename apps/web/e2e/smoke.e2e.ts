import { expect, test } from '@playwright/test';
import { center, drag, signIn } from './helpers';

const HOUR = 48;

test('drag to create, move and resize, persisted across reload', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  const column = (date: string) => `.day-col[data-date="${date}"]`;
  // The grid opens at 07:00; Thursday 08:00–09:00 is free.
  const thursday = (await page.locator(column('2026-12-03')).boundingBox())!;
  const at = (hour: number) => ({
    x: thursday.x + thursday.width / 2,
    y: thursday.y + hour * HOUR + 2,
  });
  await drag(page, at(8), { x: at(9).x, y: at(9).y - 4 });
  await page.getByLabel('Tiêu đề').fill('Phỏng vấn');
  await page.getByRole('button', { name: 'Lưu' }).click();
  const event = page.getByRole('button', { name: /^Phỏng vấn/ });
  await expect(event).toHaveAccessibleName(/03\/12\/2026, 08:00–09:00/);

  // Move one day earlier and one hour later.
  const from = await center(page, '[data-event="Phỏng vấn"]');
  const wednesday = await center(page, column('2026-12-02'));
  await drag(page, from, { x: wednesday.x, y: from.y + HOUR });
  await expect(event).toHaveAccessibleName(/02\/12\/2026, 09:00–10:00/);
  await expect(page.getByText('Đã cập nhật')).toBeVisible();

  // Stretch by one hour.
  const handle = await center(page, '[data-resize="Phỏng vấn"]');
  await drag(page, handle, { x: handle.x, y: handle.y + HOUR });
  await expect(event).toHaveAccessibleName(/09:00–11:00/);

  await page.reload();
  await expect(event).toHaveAccessibleName(/02\/12\/2026, 09:00–11:00/);

  // Keyboard equivalent.
  await event.focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Shift+ArrowDown');
  await page.keyboard.press('Enter');
  await expect(event).toHaveAccessibleName(/09:15–11:30/);
});

test('month view drag, resize and keyboard move across days', async ({
  page,
}) => {
  await signIn(page, 'Tháng');
  const cell = (date: string) => `.cell[data-date="${date}"]`;
  await page
    .getByRole('button', { name: 'Tạo sự kiện ngày 15/12/2026' })
    .click();
  await page.getByLabel('Tiêu đề').fill('Du lịch');
  await page.getByRole('checkbox', { name: 'Cả ngày' }).check();
  await page.getByRole('button', { name: 'Lưu' }).click();
  const trip = page.locator('[data-event="Du lịch"]');
  await expect(trip).toHaveCount(1);

  const from = await center(page, '[data-event="Du lịch"]');
  await drag(page, from, await center(page, cell('2026-12-17')));
  await expect(trip).toHaveAccessibleName(/17\/12\/2026/);
  await expect(page.getByRole('dialog')).toHaveCount(0);

  const handle = await center(page, '[data-resize="Du lịch"]');
  await drag(page, handle, await center(page, cell('2026-12-19')));
  await expect(trip).toHaveCount(3);

  await trip.first().focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await expect(trip.first()).toHaveAccessibleName(/19\/12\/2026/);
});

test('week view keyboard move keeps focus across columns', async ({ page }) => {
  await signIn(page, 'Tuần');
  const event = page.locator('[data-event="Ăn trưa với Chi"]');
  await event.focus();
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('Enter');
  await expect(event).toHaveAccessibleName(/01\/12\/2026, 12:00–13:00/);

  await expect(page.getByText('Đã cập nhật')).toBeVisible();
  await page.waitForLoadState('networkidle');
  await expect(event).toBeFocused();

  // A drag that stays in its column must not open the editor.
  const from = await center(page, '[data-event="Ăn trưa với Chi"]');
  await drag(page, from, { x: from.x, y: from.y + HOUR });
  await expect(event).toHaveAccessibleName(/13:00–14:00/);
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('create a lunar yearly event and see it next year', async ({ page }) => {
  await signIn(page, 'Tháng');
  await page
    .getByRole('gridcell')
    .filter({ has: page.getByLabel('Thứ Sáu 18/12/2026') })
    .click({ position: { x: 60, y: 90 } });
  await page.getByLabel('Tiêu đề').fill('Giỗ bà');
  await page.getByLabel('Lặp lại').selectOption('lunarYearly');
  await expect(page.getByLabel('Ngày âm', { exact: true })).toHaveValue('10');
  await expect(page.getByLabel('Tháng âm', { exact: true })).toHaveValue('11');
  await page.getByRole('button', { name: 'Lưu' }).click();
  await expect(
    page.locator('[data-date="2026-12-18"] [data-event="Giỗ bà"]'),
  ).toBeVisible();

  // 10/11 lunar falls on 07/12 in 2027.
  for (let i = 0; i < 12; i++)
    await page.getByRole('button', { name: 'Sau', exact: true }).click();
  await expect(page.locator('[data-event="Giỗ bà"]')).toHaveCount(1);
  await expect(
    page.locator('[data-date="2027-12-07"] [data-event="Giỗ bà"]'),
  ).toBeVisible();
});

test('long press moves an event on a phone @touch', async ({ page }) => {
  await signIn(page, 'Ngày');
  const event = page.locator('[data-event="Thời gian tập trung"]');
  await event.scrollIntoViewIfNeeded();
  const box = (await event.boundingBox())!;
  const x = box.x + box.width / 2;
  const y = box.y + 20;
  const cdp = await page.context().newCDPSession(page);
  const touch = (type: string, points: { x: number; y: number }[]) =>
    cdp.send('Input.dispatchTouchEvent', {
      type: type as 'touchStart',
      touchPoints: points,
    });
  await touch('touchStart', [{ x, y }]);
  await page.waitForTimeout(500);
  for (let i = 1; i <= 6; i++) await touch('touchMove', [{ x, y: y - i * 8 }]);
  await touch('touchEnd', []);
  await expect(event).toHaveAccessibleName(/13:00–16:00/);
});

test('the seeded demo account can sign in and out', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Đăng nhập' }).click();
  await page.getByRole('button', { name: 'Cài đặt' }).click();
  await page.getByRole('button', { name: 'Đăng xuất' }).click();
  await expect(page.getByLabel('Mật khẩu')).toBeVisible();
});

test('edit scopes persist on a series', async ({ page }) => {
  await signIn(page, 'Tuần');
  const series = page.locator('[data-event="Họp giao ban"]');
  const next = page.getByRole('button', { name: 'Sau', exact: true });
  // Moves Monday 07/12 by 15 minutes with the chosen scope.
  const nudge = async (scope: string) => {
    await series.first().focus();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await page.getByRole('radio', { name: scope }).check();
    await page.getByRole('button', { name: 'Xác nhận' }).click();
    await expect(page.getByRole('dialog')).toHaveCount(0);
  };
  await next.click();
  await expect(series.first()).toHaveAccessibleName(/07\/12\/2026, 09:00/);
  await nudge('Chỉ sự kiện này');
  await expect(series.first()).toHaveAccessibleName(/07\/12\/2026, 09:15/);
  await expect(series.nth(1)).toHaveAccessibleName(/09\/12\/2026, 09:00/);

  await next.click();
  await expect(series.first()).toHaveAccessibleName(/14\/12\/2026, 09:00/);
  await nudge('Sự kiện này và các sự kiện sau');
  await expect(series.nth(2)).toHaveAccessibleName(/18\/12\/2026, 09:15/);

  await nudge('Tất cả sự kiện trong chuỗi');
  await expect(series.first()).toHaveAccessibleName(/14\/12\/2026, 09:30/);

  // Earlier history survives the split.
  await page.getByRole('button', { name: 'Trước' }).first().click();
  await expect(series.first()).toHaveAccessibleName(/07\/12\/2026, 09:15/);
  await expect(series.nth(1)).toHaveAccessibleName(/09\/12\/2026, 09:00/);
});
