import { devices, expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';
import { account } from './accounts';
import { demoAccount, open, openTool } from './helpers';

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
    test(`M4 ${size} ${scheme}`, async ({ browser, baseURL }) => {
      const context = await browser.newContext({
        ...use,
        baseURL,
        colorScheme: scheme,
        serviceWorkers: 'allow',
        locale: 'vi-VN',
        timezoneId: 'Asia/Ho_Chi_Minh',
      });
      const page = await context.newPage();
      const shot = (name: string) =>
        page.screenshot({
          path: `screenshots/m4-${size}-${scheme}-${name}.png`,
          animations: 'disabled',
        });
      const close = () =>
        page.getByRole('button', { name: 'Đóng', exact: true }).click();
      const tool = (name: string | RegExp) =>
        page.getByRole('button', { name, exact: true }).click();
      const menu = async (target: Page) => {
        if (size === 'mobile')
          await target.getByRole('button', { name: 'Mở bảng lịch' }).click();
      };
      await demoAccount(page);
      for (const [title, due] of [
        ['Đóng học phí cho con', '2026-12-01T17:00:00+07:00'],
        ['Mua hoa cúng rằm', '2026-12-04T18:00:00+07:00'],
        ['Gửi báo cáo quý', '2026-12-10T17:00:00+07:00'],
        ['Đặt bánh sinh nhật', undefined],
      ])
        await page.request.post('/api/v1/tasks', {
          data: { title, done: false, ...(due ? { due } : {}) },
        });
      await open(page, 'Tuần');
      await page.waitForFunction(() => !!navigator.serviceWorker.controller);
      await shot('week');

      await tool('Tìm kiếm');
      await page.getByRole('searchbox').fill('họp');
      await expect(page.getByRole('status')).toContainText('kết quả');
      await shot('search');
      await close();

      await menu(page);
      await tool('Việc cần làm');
      await expect(page.getByText('Gửi báo cáo quý')).toBeVisible();
      await shot('tasks');
      await close();

      await menu(page);
      if (size === 'mobile') await tool('Nhập / xuất .ics');
      else await openTool(page, 'Nhập / xuất .ics');
      await shot('ics');
      await close();

      await page.reload();
      await expect(page.locator('[aria-busy="false"]')).toBeVisible();
      await context.setOffline(true);
      await page.reload();
      await expect(page.getByText(/Đang ngoại tuyến/)).toBeVisible();
      await shot('offline');
      await context.setOffline(false);
      await context.close();

      if (scheme === 'dark') return;
      const me = await account(browser, 'Phím Tắt', { ...use, baseURL });
      await me.page.goto('/');
      await expect(me.page.locator('[aria-busy="false"]')).toBeVisible();
      await me.page.keyboard.press('?');
      await me.page.screenshot({
        path: `screenshots/m4-${size}-light-shortcuts.png`,
        animations: 'disabled',
      });
      await me.context.close();
    });
