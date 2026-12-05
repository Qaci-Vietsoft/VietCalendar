// Bugs from qa/final-report.md. Each test states the wanted behaviour.
import { expect, test } from '@playwright/test';
import { account } from './accounts';
import { openTool, pickView, signIn } from './helpers';

// F1.
test('colleagues’ calendars can be told apart in the sidebar', async ({
  browser,
}) => {
  const viewer = await account(browser, 'Người Xem');
  const first = await account(browser, 'Đồng Nghiệp Một');
  const second = await account(browser, 'Đồng Nghiệp Hai');
  // Busy-only colleagues are not listed, so they share the details.
  for (const colleague of [first, second]) {
    const response = await colleague.page.request.put(
      `/api/v1/calendars/${colleague.primary.id}/acl`,
      {
        data: [
          { principalType: 'user', principalId: viewer.id, role: 'details' },
        ],
      },
    );
    expect(response.ok(), await response.text()).toBe(true);
  }
  await viewer.page.goto('/');
  const rows = viewer.page.locator('.calendar-row:not(.holidays)');
  await expect(rows.first()).toBeVisible();
  for (const colleague of [first, second])
    await expect(rows.filter({ hasText: colleague.name })).toHaveCount(1, {
      timeout: 2000,
    });
  // Other people's calendars wait to be turned on.
  await expect(
    rows.filter({ hasText: first.name }).getByRole('checkbox'),
  ).not.toBeChecked();
  await Promise.all([viewer, first, second].map((x) => x.context.close()));
});

// F2.
test('Escape still closes a dialog after its button was used', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  await openTool(page, 'Nhập / xuất .ics');
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Tải tệp .ics' }).click();
  await download;
  await expect(page.getByText(/^Đã tải /)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0, { timeout: 2000 });
});

// F3.
test('agenda does not repeat the full time range on each day of a trip', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  const calendars = (await (
    await page.request.get('/api/v1/calendars')
  ).json()) as { id: string; name: string }[];
  const response = await page.request.post('/api/v1/events', {
    data: {
      calendarId: calendars.find((c) => c.name === 'Công việc')!.id,
      title: 'Công tác Huế',
      when: {
        start: '2026-12-08T14:00:00+07:00',
        end: '2026-12-10T09:00:00+07:00',
        timezone: 'Asia/Ho_Chi_Minh',
      },
      kind: 'event',
      busy: true,
      guests: [],
      resourceIds: [],
      reminders: [],
    },
  });
  expect(response.ok()).toBe(true);
  await page.reload();
  await pickView(page, 'Lịch biểu');
  const days = page.locator('.agenda-items [data-event="Công tác Huế"]');
  await expect(days).toHaveCount(3);
  await expect(days.nth(1)).not.toContainText('14:00–09:00', { timeout: 2000 });
});
