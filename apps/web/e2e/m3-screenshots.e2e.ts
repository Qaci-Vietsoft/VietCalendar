import { newEvent, openTool, pickView } from './helpers';
import { devices, expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';

const sizes = {
  desktop: { viewport: { width: 1440, height: 900 } },
  mobile: {
    viewport: devices['Pixel 7'].viewport,
    isMobile: true,
    hasTouch: true,
    deviceScaleFactor: 2,
  },
};

// Uses the seeded administrator and real time, like the seeded reservations.
for (const [size, use] of Object.entries(sizes))
  test(`M3 ${size}`, async ({ browser, baseURL }) => {
    const options = {
      ...use,
      baseURL,
      locale: 'vi-VN',
      timezoneId: 'Asia/Ho_Chi_Minh',
    };
    const context = await browser.newContext(options);
    const page = await context.newPage();
    const shot = (target: Page, name: string) =>
      target.screenshot({
        path: `screenshots/m3-${size}-${name}.png`,
        animations: 'disabled',
      });
    const menu = async () => {
      if (size === 'mobile')
        await page.getByRole('button', { name: 'Mở bảng lịch' }).click();
    };
    await page.goto('/');
    await page.getByRole('button', { name: 'Đăng nhập' }).click();
    await pickView(page, 'Lịch biểu');
    await menu();
    await page.getByRole('button', { name: 'Phòng và thiết bị' }).click();
    const room = page.getByRole('checkbox', { name: 'Xem lịch Phòng Sen' });
    await room.check();
    await page.getByText('Lọc phòng').click();
    await room.scrollIntoViewIfNeeded();
    await shot(page, 'resources');
    // A reload closes the drawer on phones.
    await page.reload();
    await menu();
    await newEvent(page);
    await page.getByRole('button', { name: 'Đặt phòng, thiết bị' }).click();
    await page
      .getByRole('checkbox', { name: 'Phòng Sen', exact: true })
      .check();
    await page
      .getByRole('checkbox', { name: 'Phòng Sen', exact: true })
      .scrollIntoViewIfNeeded();
    await shot(page, 'room-picker');
    await page.getByRole('button', { name: 'Đóng' }).click();

    await menu();
    if (size === 'mobile')
      await page.getByRole('button', { name: 'Danh bạ' }).click();
    else await openTool(page, 'Danh bạ');
    await expect(page.getByRole('heading', { name: 'Chú Ba' })).toBeVisible();
    await shot(page, 'contacts');

    await menu();
    await page.getByRole('button', { name: 'Lịch hẹn' }).click();
    await expect(
      page.getByRole('heading', { name: 'Tư vấn 30 phút' }),
    ).toBeVisible();
    await shot(page, 'schedules');
    await page.getByRole('button', { name: 'Sửa “Tư vấn 30 phút”' }).click();
    await shot(page, 'schedule-editor');

    const outside = await browser.newContext(options);
    const guest = await outside.newPage();
    await guest.goto('/book/tu-van');
    const times = guest
      .getByRole('radiogroup', { name: 'Chọn giờ' })
      .getByRole('radio');
    await times.first().click();
    const email = `anh-${size}-${Date.now()}@example.com`;
    await guest.getByLabel('Họ và tên').fill('Lê Hoàng Chi');
    await guest.getByLabel('Email').fill(email);
    await shot(guest, 'booking');
    await guest.getByRole('button', { name: 'Xác nhận đặt lịch' }).click();
    await guest.getByRole('link', { name: 'Đổi hoặc hủy lịch hẹn' }).click();
    await expect(guest.getByText('Đã xác nhận')).toBeVisible();
    await shot(guest, 'manage');
    await guest.getByRole('button', { name: 'Đổi giờ' }).click();
    await times.nth(2).click();
    await shot(guest, 'reschedule');
    // Free the seeded schedule's daily cap again.
    guest.on('dialog', (dialog) => void dialog.accept());
    await guest.getByRole('button', { name: 'Hủy', exact: true }).click();
    await guest.getByRole('button', { name: 'Hủy lịch hẹn' }).click();
    await expect(guest.getByText('Đã hủy')).toBeVisible();
    await Promise.all([context.close(), outside.close()]);
  });
