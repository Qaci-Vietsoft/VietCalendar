import { expect, test } from '@playwright/test';
import type { Page } from '@playwright/test';
import { account, week } from './accounts';
import { center, pickView, signIn } from './helpers';

const HOUR = 48;
const draft = (page: Page) => page.locator('.block.draft');
const quick = (page: Page) => page.getByRole('dialog', { name: 'Tạo nhanh' });
const peek = (page: Page) =>
  page.getByRole('dialog', { name: 'Chi tiết sự kiện' });

/** A point in Thursday's column, which is free in the morning. */
async function slot(page: Page, hour: number) {
  const box = (await page
    .locator('.day-col[data-date="2026-12-03"]')
    .boundingBox())!;
  return { x: box.x + box.width / 2, y: box.y + hour * HOUR + 1, box };
}

test('a click draws a 30 minute draft with the popover beside it', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  // 08:20 snaps back to the quarter hour.
  const at = await slot(page, 8 + 20 / 60);
  await page.mouse.click(at.x, at.y);
  await expect(draft(page)).toHaveText('08:15–08:45');
  const block = (await draft(page).boundingBox())!;
  await expect
    .poll(async () => {
      const pop = (await quick(page).boundingBox())!;
      return Math.min(
        Math.abs(pop.x - (block.x + block.width) - 8),
        Math.abs(block.x - (pop.x + pop.width) - 8),
      );
    })
    .toBeLessThan(12);
  await page.keyboard.press('Escape');
  await expect(draft(page)).toHaveCount(0);

  // A press outside removes the draft and does not draw another.
  await page.mouse.click(at.x, at.y);
  await expect(draft(page)).toBeVisible();
  const other = (await page
    .locator('.day-col[data-date="2026-11-30"]')
    .boundingBox())!;
  await page.mouse.click(other.x + 20, at.y + 4 * HOUR);
  await expect(draft(page)).toHaveCount(0);
  await expect(quick(page)).toHaveCount(0);

  // Dragging stretches the draft while the button is down.
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x, at.y + HOUR, { steps: 6 });
  await expect(draft(page)).toHaveText('08:15–09:15');
  await page.mouse.up();
  await expect(quick(page)).toBeVisible();
});

test('the event popover sits by its chip and moves to the next', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  const beside = async (title: string) => {
    const chip = (await page.locator(`[data-event="${title}"]`).boundingBox())!;
    await expect
      .poll(async () => {
        const pop = (await peek(page).boundingBox())!;
        return Math.min(
          Math.abs(pop.x - (chip.x + chip.width) - 8),
          Math.abs(chip.x - (pop.x + pop.width) - 8),
        );
      })
      .toBeLessThan(12);
  };
  await page.locator('[data-event="Duyệt thiết kế"]').click();
  await beside('Duyệt thiết kế');
  expect(
    await peek(page).evaluate((el) => getComputedStyle(el).animationDuration),
  ).toBe('0.13s');
  // No dimmed page behind it.
  await expect(page.locator('.backdrop')).toHaveCount(0);
  await page.locator('[data-event="Gọi khách hàng Nhật"]').click();
  await expect(peek(page)).toHaveCount(1);
  await expect(peek(page)).toContainText('Gọi khách hàng Nhật');
  await beside('Gọi khách hàng Nhật');
  await page.mouse.click(5, 500);
  await expect(peek(page)).toHaveCount(0);

  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.locator('[data-event="Duyệt thiết kế"]').click();
  expect(
    await peek(page).evaluate((el) => getComputedStyle(el).animationName),
  ).toBe('none');
});

test('a drag lifts the event, shows its new time and can be undone', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  const event = page.locator('[data-event="Duyệt thiết kế"]');
  const from = await center(page, '[data-event="Duyệt thiết kế"]');
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x, from.y + HOUR, { steps: 6 });
  await expect(page.locator('.block.lifted time')).toHaveText('11:00–12:30');
  await expect(page.locator('.drag-origin')).toHaveCount(1);
  await page.mouse.up();
  await expect(page.locator('.drag-origin')).toHaveCount(0);

  const snackbar = page.locator('.toast', { hasText: 'Đã dời sự kiện' });
  await expect(snackbar).toBeVisible();
  const box = (await snackbar.boundingBox())!;
  expect(box.x).toBeLessThan(40);
  expect(box.y + box.height).toBeGreaterThan(page.viewportSize()!.height - 40);
  await snackbar.getByRole('button', { name: 'Hoàn tác' }).click();
  await expect(event).toHaveAccessibleName(/10:00–11:30/);
});

test('the grid keeps its place across views and steps', async ({ page }) => {
  await signIn(page, 'Tuần');
  await page.reload();
  const grid = page.locator('.time-scroll');
  const top = () => grid.evaluate((el) => el.scrollTop);
  // 10:20 now, so the grid opens at 09:20.
  await expect.poll(top).toBe(Math.round((9 + 20 / 60) * HOUR));
  await grid.evaluate((el) => (el.scrollTop = 600));
  await page.keyboard.press('j');
  expect(await top()).toBe(600);
  await page.keyboard.press('m');
  await page.keyboard.press('w');
  await expect.poll(top).toBe(600);
  await page.keyboard.press('t');
  await expect.poll(top).toBe(Math.round((9 + 20 / 60) * HOUR));
});

test('Tìm người shows details or "Bận" depending on sharing', async ({
  browser,
}) => {
  const viewer = await account(browser, 'Người Xem');
  const open = await account(browser, 'Chia Sẻ Chi Tiết');
  const shy = await account(browser, 'Chỉ Rảnh Bận');
  const add = async (who: typeof open, title: string, calendarId: string) => {
    const response = await who.page.request.post('/api/v1/events', {
      data: {
        calendarId,
        title,
        when: {
          start: '2026-12-02T09:00:00+07:00',
          end: '2026-12-02T10:00:00+07:00',
          timezone: 'Asia/Ho_Chi_Minh',
        },
        kind: 'event',
        busy: true,
        guests: [],
        resourceIds: [],
        reminders: [],
      },
    });
    expect(response.ok(), await response.text()).toBe(true);
  };
  const primary = async (who: typeof open) => {
    const list = (await (
      await who.page.request.get('/api/v1/calendars')
    ).json()) as { id: string; ownerId: string; name: string }[];
    return list.find((c) => c.ownerId === who.id)!;
  };
  const shared = await primary(open);
  await add(open, 'Phỏng vấn mở', shared.id);
  await add(shy, 'Chuyện riêng', (await primary(shy)).id);
  const granted = await open.page.request.put(
    `/api/v1/calendars/${shared.id}/acl`,
    {
      data: [
        { principalType: 'user', principalId: viewer.id, role: 'details' },
      ],
    },
  );
  expect(granted.ok(), await granted.text()).toBe(true);

  const page = viewer.page;
  await page.clock.setFixedTime(new Date('2026-12-04T10:20:00+07:00'));
  await week(page);
  const field = page.getByRole('combobox', { name: 'Tìm người' });
  // Busy-only: not under "Lịch khác", but offered by the empty search.
  await expect(page.locator('.calendars').getByText(shy.name)).toHaveCount(0);
  await field.click();
  await expect(page.getByRole('option', { name: shy.name })).toBeVisible();
  for (const person of [open, shy]) {
    await field.fill(person.email);
    await page.getByRole('option', { name: person.name }).click();
  }
  await expect(page.locator('.person-row')).toHaveCount(2);
  await expect(page.locator('.person-row').nth(0)).toContainText('chi tiết');
  await expect(page.locator('.person-row').nth(1)).toContainText('chỉ bận');
  await expect(page.locator('[data-event="Phỏng vấn mở"]')).toHaveCount(1);
  const busy = page.locator('.block.busy-block');
  await expect(busy).toHaveCount(1);
  await expect(busy).toHaveAccessibleName(new RegExp(shy.name));
  await expect(page.getByText('Chuyện riêng')).toHaveCount(0);
  await busy.click();
  await expect(page.getByText(`Bận · ${shy.name}`)).toBeVisible();

  await page.getByRole('button', { name: `Bỏ ${shy.name}` }).click();
  await expect(busy).toHaveCount(0);
  await page
    .getByRole('checkbox', { name: `Xem lịch của ${open.name}` })
    .uncheck();
  await expect(page.locator('[data-event="Phỏng vấn mở"]')).toHaveCount(0);
});

test('the event card and the editor follow the mockup layout', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  await page.locator('[data-event="Duyệt thiết kế"]').click();
  const card = peek(page);
  await expect(card).toContainText('Thứ Ba, 1 tháng 12 · 10:00 – 11:30');
  await expect(card).toContainText('âm lịch');
  // Actions are icons across the top, above the title.
  const title = (await card.getByRole('heading').boundingBox())!;
  for (const name of ['Sửa', 'Xóa', 'Thêm thao tác', 'Đóng']) {
    const button = (await card
      .getByRole('button', { name, exact: true })
      .boundingBox())!;
    expect(button.y + button.height / 2).toBeLessThan(title.y);
  }
  await card.getByRole('button', { name: 'Sửa', exact: true }).click();
  const editor = page.getByRole('dialog', { name: 'Sửa sự kiện' });
  await expect(
    editor.locator('.irow > .icon, .irow > .swatch'),
  ).not.toHaveCount(0);
  await expect(editor.getByLabel('Tiêu đề')).toHaveValue('Duyệt thiết kế');
});

test('quick create has type tabs and saves a task', async ({ page }) => {
  await signIn(page, 'Tuần');
  const at = await slot(page, 8);
  await page.mouse.click(at.x, at.y);
  await expect(quick(page).getByRole('tab')).toHaveText([
    'Sự kiện',
    'Việc cần làm',
    'Lịch hẹn',
  ]);
  await quick(page).getByRole('tab', { name: 'Việc cần làm' }).click();
  await quick(page).getByLabel('Tiêu đề').fill('Gửi hợp đồng');
  await page.keyboard.press('Enter');
  await expect(page.getByText('Đã thêm việc cần làm')).toBeVisible();
  const tasks = await (await page.request.get('/api/v1/tasks')).json();
  expect(tasks).toContainEqual(
    expect.objectContaining({ title: 'Gửi hợp đồng', done: false }),
  );

  // Guests and a place can be added without leaving the popover.
  await page.mouse.click(at.x, at.y);
  await quick(page).getByRole('button', { name: 'Thêm khách' }).click();
  await quick(page)
    .getByRole('combobox', { name: 'Khách mời' })
    .fill('khach@example.com');
  await page.keyboard.press('Enter');
  await quick(page)
    .getByRole('button', { name: 'Thêm phòng hoặc địa điểm' })
    .click();
  await quick(page).getByLabel('Địa điểm').fill('Quán cà phê');
  await quick(page).getByLabel('Tiêu đề').fill('Gặp khách');
  await expect(quick(page)).toBeInViewport({ ratio: 1 });
  await quick(page).getByRole('button', { name: 'Lưu' }).click();
  await page.locator('[data-event="Gặp khách"]').click();
  await expect(peek(page)).toContainText('Quán cà phê');
  await expect(peek(page)).toContainText('1 khách');
  // A reply that is still pending is a plain mark, not a lifted chip.
  const mark = peek(page).locator('.mark.pending');
  await expect(mark).toHaveCount(1);
  expect(await mark.evaluate((el) => getComputedStyle(el).boxShadow)).toBe(
    'none',
  );
});

test('a phone keeps notices and settings under the avatar @mobile', async ({
  page,
}) => {
  await signIn(page, 'Lịch biểu');
  await expect(page.locator('.topbar .bell')).toBeHidden();
  const avatar = page.getByRole('button', { name: /^Tài khoản/ });
  await expect(avatar).toBeInViewport({ ratio: 0.99 });
  await avatar.click();
  await expect(page.getByRole('menu')).toBeInViewport({ ratio: 0.99 });
  await page.getByRole('menuitem', { name: /^Thông báo/ }).click();
  await expect(page.getByRole('dialog', { name: 'Thông báo' })).toBeVisible();
  await page.keyboard.press('Escape');
  await avatar.click();
  await page.getByRole('menuitem', { name: 'Cài đặt' }).click();
  await expect(page.getByRole('dialog', { name: 'Cài đặt' })).toBeVisible();
});

test('the phone header names the month and opens the picker @mobile', async ({
  page,
}) => {
  await signIn(page, 'Lịch biểu');
  const title = page.getByRole('heading', { level: 1 });
  await expect(title).toHaveText('Tháng 12');
  // Left to right: month, search, today, avatar.
  const x = async (name: string | RegExp) =>
    (await page.getByRole('button', { name, exact: true }).boundingBox())!.x;
  const order = [
    await x('Chọn ngày'),
    await x('Tìm kiếm'),
    await x('Hôm nay'),
    await x(/^Tài khoản/),
  ];
  expect(order).toEqual([...order].sort((a, b) => a - b));
  const picker = page.getByRole('dialog', { name: 'Chọn ngày' });
  for (const opener of [
    title,
    page.getByRole('button', { name: 'Chọn ngày' }),
  ]) {
    await opener.click();
    await expect(picker).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(picker).toHaveCount(0);
  }
  await title.click();
  await picker.getByRole('button', { name: 'Sau – tháng' }).click();
  await picker.getByRole('button', { name: /^15\/01\/2027/ }).click();
  await expect(title).toHaveText('Tháng 1, 2027');
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(page.viewportSize()!.width);
});

test('the week title names the month; quick create takes the primary calendar', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  const title = page.getByRole('heading', { level: 1 });
  await expect(title).toHaveText('Th 11 – Th 12, 2026');
  await page.keyboard.press('j');
  await expect(title).toHaveText('Tháng 12, 2026');
  await page.keyboard.press('k');
  const at = await slot(page, 8);
  await page.mouse.click(at.x, at.y);
  // "Công việc" and "Gia đình" sort before it.
  await expect(
    quick(page).getByLabel('Lịch').locator('option:checked'),
  ).toHaveText('Lịch cá nhân');
});

test('phone lunar labels sit under the day number @mobile', async ({
  page,
}) => {
  await signIn(page, 'Tháng');
  const cells = page.locator('.month .cell:has(.lunar.key)');
  await expect(cells.first()).toBeVisible();
  for (const cell of await cells.all()) {
    const number = (await cell.locator('.num').boundingBox())!;
    const lunar = (await cell.locator('.lunar').boundingBox())!;
    expect(lunar.y).toBeGreaterThanOrEqual(number.y + number.height - 0.5);
  }
  await expect(page.locator('.month .lunar:not(.key)').first()).toBeHidden();
});

test('the agenda shows lunar dates on mùng 1 and rằm only @mobile', async ({
  page,
}) => {
  await signIn(page, 'Lịch biểu');
  const shown = page.locator('.agenda h3 .lunar:visible');
  await expect(shown.first()).toBeVisible();
  for (const text of await shown.allInnerTexts())
    expect(text.trim()).toMatch(/^(ÂL 1\/\d+N?|15\/\d+N?)$/);
});

const lunarButton = (page: Page) =>
  page.getByRole('button', { name: 'Hiện lịch âm' });

test('the lunar button and L show every day, kept over a reload', async ({
  page,
}) => {
  await signIn(page, 'Tuần');
  const head = page.locator('.head-day .lunar:visible');
  // 30/11–06/12 holds neither mùng 1 nor rằm.
  await expect(head).toHaveCount(0);
  await lunarButton(page).click();
  await expect(head).toHaveCount(7);
  // 04/12/2026 is the 26th of lunar month 10.
  await expect(head.nth(4)).toHaveText('26/10', { useInnerText: true });
  await page.reload();
  await expect(lunarButton(page)).toHaveAttribute('aria-pressed', 'true');
  await expect(head).toHaveCount(7);

  await pickView(page, 'Tháng');
  const cell = (d: string) => page.locator(`.cell[data-date="${d}"] .lunar`);
  await expect(cell('2026-12-04')).toHaveText('26', { useInnerText: true });
  await expect(cell('2026-12-09')).toHaveText('Tháng 11 âm', {
    useInnerText: true,
  });
  await page.keyboard.press('l');
  await expect(lunarButton(page)).toHaveAttribute('aria-pressed', 'false');
  await expect(cell('2026-12-04')).toBeHidden();
  await expect(cell('2026-12-09')).toHaveText('1/11', { useInnerText: true });

  await pickView(page, 'Lịch biểu');
  const agenda = page.locator('.agenda h3 .lunar:not(.key):visible');
  await expect(agenda).toHaveCount(0);
  await page.keyboard.press('l');
  await expect(agenda.first()).toHaveText(/^\s*\d+\/\d+N?$/);
});

test('a tap on a day number tells the full lunar date @touch', async ({
  page,
}) => {
  await signIn(page, 'Tháng');
  await lunarButton(page).tap();
  await expect(
    page.locator('.cell[data-date="2026-12-05"] .lunar'),
  ).toBeVisible();
  const number = page.getByRole('button', { name: 'Thứ Bảy 05/12/2026' });
  await number.tap();
  const tip = page.locator('.lunar-tip');
  await expect(tip).toHaveText('05/12/2026 · 27 tháng 10 âm lịch');
  await expect(tip).toBeInViewport({ ratio: 1 });
  await page.locator('.day-list h3').tap();
  await expect(tip).toHaveCount(0);
  await number.tap();
  await number.tap();
  await expect(page.locator('.time-view.cols-1')).toBeVisible();
});

test('the manual is a clean page with a back button', async ({ page }) => {
  await signIn(page, 'Tuần');
  await page.goto('/help/tim-nguoi');
  await expect(page.locator('article h1')).toBeVisible();
  await expect(page.locator('.topbar, .sidebar')).toHaveCount(0);
  const list = (await page.locator('.toc').boundingBox())!;
  const text = (await page.locator('article').boundingBox())!;
  expect(text.x).toBeGreaterThan(list.x + list.width);
  await page.getByRole('button', { name: 'Lịch', exact: true }).click();
  await expect(page.locator('.sidebar')).toBeVisible();
});

test.describe('first run', () => {
  test.use({ storageState: { cookies: [], origins: [] } });

  test('help menu, manual and tour', async ({ page }) => {
    await signIn(page, 'Tuần');
    const tour = page.getByRole('region', { name: 'Giới thiệu nhanh' });
    for (const step of ['1 / 4', '2 / 4', '3 / 4']) {
      await expect(tour).toContainText(step);
      await expect(tour).toBeInViewport({ ratio: 1 });
      await tour.getByRole('button', { name: 'Tiếp' }).click();
    }
    await tour.getByRole('button', { name: 'Xong' }).click();
    await page.reload();
    await expect(page.locator('[aria-busy="false"]')).toBeVisible();
    await expect(tour).toHaveCount(0);

    const help = page.getByRole('button', { name: 'Trợ giúp' });
    await help.click();
    await expect(page.getByRole('menuitem')).toHaveText([
      'Hướng dẫn sử dụng',
      'Phím tắt?',
      'Có gì mới',
      'Xem lại giới thiệu',
    ]);
    await page.keyboard.press('Escape');
    await expect(page.getByRole('menu')).toHaveCount(0);
    await help.click();
    await page.getByRole('menuitem', { name: 'Xem lại giới thiệu' }).click();
    await expect(tour).toBeVisible();
    await tour.getByRole('button', { name: 'Bỏ qua' }).click();

    await page.goto('/help/tim-nguoi');
    await expect(
      page.getByRole('heading', { level: 1, name: 'Tìm người' }),
    ).toBeVisible();
    await page
      .getByRole('navigation', { name: 'Hướng dẫn sử dụng' })
      .getByRole('link', { name: 'Phím tắt', exact: true })
      .click();
    await expect(page).toHaveURL(/\/help\/phim-tat$/);
    await page.goBack();
    await expect(page).toHaveURL(/\/help\/tim-nguoi$/);
  });
});
