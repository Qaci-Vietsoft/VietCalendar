import { expect, test } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { account, invitePath, pick, shareBusy, week } from './accounts';
import { editPeeked, newEvent } from './helpers';

test('two accounts propose and agree on a replacement time', async ({
  browser,
}) => {
  const organizer = await account(browser, 'Tổ Chức');
  const guest = await account(
    browser,
    'Khách Mời',
    {},
    'linh@vietcalendar.local',
  );
  const outsider = `khach-${randomUUID().slice(0, 8)}@example.com`;
  const a = organizer.page;
  const b = guest.page;
  const meeting = (page: typeof a) =>
    page.locator('[data-event="Chốt kế hoạch"]');

  // The organizer invites a colleague from the directory and an outsider.
  await week(a);
  await newEvent(a);
  await a.getByLabel('Tiêu đề').fill('Chốt kế hoạch');
  await pick(a, 'Khách mời', guest.email);
  await a.getByRole('combobox', { name: 'Khách mời' }).fill(outsider);
  await a.keyboard.press('Enter');
  await a.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(meeting(a)).toHaveAccessibleName(/04\/12\/2026, 09:00–10:00/);

  // The colleague finds it on their own calendar and proposes another time.
  await week(b);
  await expect(meeting(b)).toHaveAccessibleName(/09:00–10:00, Chưa trả lời/);
  await meeting(b).click();
  await b.getByRole('button', { name: 'Đề xuất giờ khác' }).click();
  await b.getByLabel('Từ', { exact: true }).fill('15:00');
  await b.getByLabel('Đến', { exact: true }).fill('16:00');
  await b.getByRole('button', { name: 'Gửi đề xuất' }).click();
  await expect(b.getByText('Đã gửi đề xuất')).toBeVisible();
  await b.getByRole('button', { name: 'Đóng' }).click();

  // The outsider answers from the mailed link, without an account.
  const anonymous = await browser.newContext({
    locale: 'vi-VN',
    timezoneId: 'Asia/Ho_Chi_Minh',
  });
  const c = await anonymous.newPage();
  await c.goto(await invitePath(c, outsider));
  await expect(c.getByRole('heading', { name: 'Chốt kế hoạch' })).toBeVisible();
  await c.getByRole('radio', { name: 'Có thể' }).click();
  await c.getByLabel(/Lời nhắn/).fill('Tôi vào trễ 10 phút');
  await c.getByRole('button', { name: 'Gửi phản hồi' }).click();
  await expect(c.getByText('Câu trả lời hiện tại: Có thể')).toBeVisible();

  // The organizer reads both and applies the proposal.
  await meeting(a).click();
  await editPeeked(a);
  const responses = a.getByRole('region', { name: 'Phản hồi của khách' });
  await expect(responses).toContainText('Tôi vào trễ 10 phút');
  await responses
    .getByRole('button', { name: `Dùng giờ ${guest.email} đề xuất` })
    .click();
  await a.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(meeting(a)).toHaveAccessibleName(/15:00–16:00/);

  // The colleague accepts the new time and the organizer sees it.
  await b.reload();
  await expect(meeting(b)).toHaveAccessibleName(/15:00–16:00/);
  await meeting(b).click();
  await b.getByRole('radio', { name: 'Tham dự', exact: true }).click();
  await expect(b.getByText('Đã gửi phản hồi: Tham dự')).toBeVisible();
  await meeting(a).click();
  await expect(a.locator(`[data-attendee="${guest.email}"]`)).toContainText(
    'Tham dự',
  );

  // The outsider's link shows the agreed time too.
  await c.reload();
  await expect(c.getByLabel('Thời gian')).toContainText('15:00–16:00');
  await Promise.all(
    [organizer.context, guest.context, anonymous].map((x) => x.close()),
  );
});

test('the assistant suggests a slot around a colleague’s busy time', async ({
  browser,
}) => {
  const organizer = await account(browser, 'Điều Phối');
  const colleague = await account(browser, 'Đồng Nghiệp');
  await shareBusy(colleague, organizer);
  const response = await colleague.page.request.post('/api/v1/events', {
    data: {
      calendarId: colleague.primary.id,
      title: 'Việc riêng',
      when: {
        start: '2026-12-04T08:00:00+07:00',
        end: '2026-12-04T11:00:00+07:00',
        timezone: 'Asia/Ho_Chi_Minh',
      },
      kind: 'focus',
      busy: true,
      guests: [],
      resourceIds: [],
      reminders: [],
    },
  });
  expect(response.ok(), await response.text()).toBe(true);

  const page = organizer.page;
  await week(page);
  await page.getByRole('button', { name: 'Tạo', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Tìm giờ chung' }).click();
  await pick(page, 'Đồng nghiệp', colleague.email);
  await expect(
    page.getByRole('img', { name: `${colleague.name} bận 08:00–11:00` }),
  ).toBeVisible();
  // Busy-only sharing never shows the title.
  await expect(page.getByRole('dialog')).not.toContainText('Việc riêng');
  await page
    .getByRole('button', { name: 'Thứ Sáu, 04/12/2026, 11:00–12:00' })
    .click();
  await expect(page.getByLabel('Giờ Bắt đầu')).toHaveValue('11:00');
  await expect(page.getByTitle(colleague.email)).toBeVisible();
  await Promise.all(
    [organizer.context, colleague.context].map((x) => x.close()),
  );
});
