import { openSettings } from './helpers';
import { devices, expect, test } from '@playwright/test';
import { account, invitePath, pick, shareBusy, week } from './accounts';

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
  test(`M2 ${size}`, async ({ browser, baseURL }) => {
    const options = { ...use, baseURL };
    const organizer = await account(browser, 'Minh An', options);
    const guest = await account(browser, 'Thu Bình', options);
    await shareBusy(guest, organizer);
    const page = organizer.page;
    const shot = (target: typeof page, name: string) =>
      target.screenshot({
        path: `screenshots/m2-${size}-${name}.png`,
        animations: 'disabled',
      });
    const menu = async () => {
      if (size === 'mobile')
        await page.getByRole('button', { name: 'Mở bảng lịch' }).click();
    };
    const outsider = `doi-tac-${organizer.id.slice(0, 8)}@example.com`;
    const create = await page.request.post('/api/v1/events', {
      data: {
        calendarId: organizer.primary.id,
        title: 'Chốt kế hoạch quý',
        location: 'Phòng Sen, tầng 3',
        when: {
          start: '2026-12-04T14:00:00+07:00',
          end: '2026-12-04T15:00:00+07:00',
          timezone: 'Asia/Ho_Chi_Minh',
        },
        kind: 'event',
        busy: true,
        guests: [{ email: guest.email, name: guest.name }, { email: outsider }],
        resourceIds: [],
        reminders: [],
      },
    });
    expect(create.ok(), await create.text()).toBe(true);
    const { id } = (await create.json()) as { id: string };
    const guestLink = await invitePath(guest.page, guest.email);
    const reply = await guest.page.request.put(`/api/v1${guestLink}/rsvp`, {
      data: { answer: 'maybe', note: 'Mình bận đầu giờ chiều' },
    });
    expect(reply.ok(), await reply.text()).toBe(true);
    const proposal = await guest.page.request.put(
      `/api/v1/events/${id}/proposal`,
      {
        data: {
          start: '2026-12-04T16:00:00+07:00',
          end: '2026-12-04T17:00:00+07:00',
          timezone: 'Asia/Ho_Chi_Minh',
        },
      },
    );
    expect(proposal.ok(), await proposal.text()).toBe(true);

    await week(guest.page);
    await guest.page.locator('[data-event="Chốt kế hoạch quý"]').click();
    await shot(guest.page, 'invitee');

    const outside = await browser.newContext({
      ...options,
      locale: 'vi-VN',
      timezoneId: 'Asia/Ho_Chi_Minh',
    });
    const link = await outside.newPage();
    await link.goto(await invitePath(link, outsider));
    await link.getByRole('button', { name: 'Đề xuất giờ khác' }).click();
    await shot(link, 'invite-link');

    await week(page);
    await page.locator('[data-event="Chốt kế hoạch quý"]').click();
    await page.getByRole('button', { name: 'Sửa', exact: true }).click();
    await page.getByRole('combobox', { name: 'Khách mời' }).fill('đồng');
    await page
      .getByRole('combobox', { name: 'Khách mời' })
      .scrollIntoViewIfNeeded();
    await shot(page, 'guest-editor');
    await page.getByRole('combobox', { name: 'Khách mời' }).fill('');
    await page
      .getByRole('region', { name: 'Phản hồi của khách' })
      .scrollIntoViewIfNeeded();
    await expect(page.getByText('Mình bận đầu giờ chiều')).toBeVisible();
    await shot(page, 'responses');
    await page.getByRole('button', { name: 'Đóng' }).click();

    await menu();
    await page.getByRole('button', { name: 'Tạo', exact: true }).click();
    await page.getByRole('menuitem', { name: 'Tìm giờ chung' }).click();
    await pick(page, 'Đồng nghiệp', guest.email);
    await expect(page.locator('.slots button').first()).toBeVisible();
    await shot(page, 'scheduler');
    await page.getByRole('button', { name: 'Đóng' }).click();

    await openSettings(page);
    await page
      .getByRole('button', { name: 'Lưu giờ làm việc' })
      .scrollIntoViewIfNeeded();
    await shot(page, 'working-hours');
    await Promise.all(
      [organizer.context, guest.context, outside].map((x) => x.close()),
    );
  });
