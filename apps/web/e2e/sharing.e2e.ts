import { expect, test } from '@playwright/test';
import { account, week } from './accounts';

test('share a calendar with a directory person and a group', async ({
  browser,
}) => {
  const owner = await account(browser, 'Chủ Lịch');
  const friend = await account(browser, 'Người Xem');
  const page = owner.page;
  const open = async () => {
    await page
      .getByRole('button', { name: `Sửa và chia sẻ “Gia đình”` })
      .click();
    await expect(page.getByLabel('Thêm người hoặc nhóm')).toBeEnabled();
  };
  const created = await page.request.post('/api/v1/calendars', {
    data: { name: 'Gia đình', color: '#c2410c', orgDefault: 'none' },
  });
  expect(created.ok(), await created.text()).toBe(true);

  await week(page);
  await open();
  const add = page.getByLabel('Thêm người hoặc nhóm');
  await add.selectOption({ label: `${friend.name} (${friend.email})` });
  await add.selectOption({ label: 'Đồng nghiệp' });
  await page
    .getByLabel('Quyền của Đồng nghiệp', { exact: true })
    .selectOption('busy');
  await page.getByRole('button', { name: 'Lưu', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await open();
  await expect(
    page.getByLabel(`Quyền của ${friend.name}`, { exact: true }),
  ).toHaveValue('details');
  await expect(
    page.getByLabel('Quyền của Đồng nghiệp', { exact: true }),
  ).toHaveValue('busy');

  await week(friend.page);
  await expect(
    friend.page.getByRole('checkbox', { name: 'Gia đình' }),
  ).toBeVisible();
  await Promise.all([owner.context, friend.context].map((x) => x.close()));
});
