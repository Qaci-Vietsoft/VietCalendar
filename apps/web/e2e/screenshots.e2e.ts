import { devices, test } from '@playwright/test';
import { pickView, signIn } from './helpers';

const sizes = {
  desktop: { viewport: { width: 1440, height: 900 } },
  mobile: {
    viewport: devices['Pixel 7'].viewport,
    isMobile: true,
    hasTouch: true,
    deviceScaleFactor: 2,
  },
};

for (const [size, use] of Object.entries(sizes))
  for (const scheme of ['light', 'dark'] as const)
    test(`${size} ${scheme}`, async ({ browser, baseURL }) => {
      const context = await browser.newContext({
        ...use,
        baseURL,
        colorScheme: scheme,
        locale: 'vi-VN',
        timezoneId: 'Asia/Ho_Chi_Minh',
      });
      const page = await context.newPage();
      const shot = (name: string) =>
        page.screenshot({
          path: `screenshots/${size}-${scheme}-${name}.png`,
          animations: 'disabled',
        });
      await signIn(page, 'Tuần');
      await page.locator('[data-event="Demo sprint"]').first().waitFor();
      await shot('week');
      for (const [tab, name] of [
        ['Tháng', 'month'],
        ['Ngày', 'day'],
        ['Lịch biểu', 'agenda'],
        ['Năm', 'year'],
      ] as const) {
        await pickView(page, tab);
        await page.waitForTimeout(250);
        await shot(name);
      }
      // Every day's lunar date, then back to the default.
      const lunar = page.getByRole('button', { name: 'Hiện lịch âm' });
      await lunar.click();
      for (const [tab, name] of [
        ['Tuần', 'lunar-week'],
        ['Tháng', 'lunar-month'],
        ['Lịch biểu', 'lunar-agenda'],
      ] as const) {
        await pickView(page, tab);
        await page.mouse.move(0, 400);
        await page.waitForTimeout(250);
        await shot(name);
      }
      await lunar.click();

      await pickView(page, 'Tháng');
      await page
        .getByRole('button', { name: 'Tạo sự kiện ngày 18/12/2026' })
        .or(page.locator('.fab'))
        .filter({ visible: true })
        .last()
        .click();
      await page.getByRole('button', { name: 'Thêm tùy chọn' }).click();
      await page.getByLabel('Tiêu đề').fill('Giỗ bà ngoại');
      await page.getByLabel('Lặp lại').selectOption('lunarYearly');
      await page.waitForTimeout(250);
      await shot('editor');
      await page.keyboard.press('Escape');

      // The new interactions, on the week view.
      await pickView(page, 'Tuần');
      if (size === 'mobile') {
        await page.getByRole('button', { name: 'Mở bảng lịch' }).click();
      }
      await page.getByRole('button', { name: 'Tạo', exact: true }).click();
      await page.waitForTimeout(300);
      await shot('create-menu');
      await page.keyboard.press('Escape');
      if (size === 'mobile') await page.keyboard.press('Escape');
      await pickView(page, 'Ngày');
      if (size === 'mobile') await page.locator('.fab').click();
      else {
        const box = (await page.locator('.day-col').boundingBox())!;
        await page.mouse.click(box.x + box.width / 3, box.y + 8 * 48 + 2);
      }
      await page.getByLabel('Tiêu đề').fill('Cà phê với Chi');
      await shot('quick-create');
      await page.keyboard.press('Escape');
      await page.locator('[data-event="Demo sprint"]').click();
      const peek = page.getByRole('dialog', { name: 'Chi tiết sự kiện' });
      await peek.getByRole('button', { name: 'Sửa' }).waitFor();
      await shot('popover');
      await peek.getByRole('button', { name: 'Xóa' }).click();
      await page.getByRole('button', { name: 'Hoàn tác' }).waitFor();
      await shot('undo');
      await context.close();
    });
