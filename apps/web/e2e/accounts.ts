import { expect } from '@playwright/test';
import type { Browser, Page } from '@playwright/test';
import { randomUUID } from 'node:crypto';
import { NOW } from './helpers';

const PASSWORD = 'VietCalendarDemo';
const MAILPIT = process.env.MAILPIT_URL ?? 'http://127.0.0.1:8025';

/** A fresh signed-in account in its own browser context. */
export async function account(
  browser: Browser,
  name: string,
  use: Parameters<Browser['newContext']>[0] = {},
  directoryEmail?: string,
) {
  const context = await browser.newContext({
    locale: 'vi-VN',
    timezoneId: 'Asia/Ho_Chi_Minh',
    ...use,
  });
  const page = await context.newPage();
  await page.clock.setFixedTime(NOW);
  const tag = randomUUID().slice(0, 8);
  const email = directoryEmail ?? `e2e-${tag}@vietcalendar.local`;
  const unique = `${name} ${tag}`;
  const response = await page.request.post(
    directoryEmail ? '/api/v1/auth/login' : '/api/v1/auth/register',
    {
      data: directoryEmail
        ? { email, password: PASSWORD }
        : { name: unique, email, password: PASSWORD },
    },
  );
  expect(response.ok(), await response.text()).toBe(true);
  const { id, name: accountName } = (await response.json()) as {
    id: string;
    name: string;
  };
  const calendars = (await (
    await page.request.get('/api/v1/calendars')
  ).json()) as {
    id: string;
    name: string;
    color: string;
    ownerId: string;
  }[];
  // The list also holds colleagues' calendars shared with everyone.
  const primary = calendars.find((c) => c.ownerId === id)!;
  return { context, page, id, email, name: accountName, primary };
}

type Account = Awaited<ReturnType<typeof account>>;

/**
 * Lets one colleague compare busy times. An organization-wide default would
 * put busy blocks on the calendars of every other test running alongside.
 */
export async function shareBusy(who: Account, viewer: Account) {
  const response = await who.page.request.put(
    `/api/v1/calendars/${who.primary.id}/acl`,
    { data: [{ principalType: 'user', principalId: viewer.id, role: 'busy' }] },
  );
  expect(response.ok(), await response.text()).toBe(true);
}

/** The path of the private link mailed to `to`. */
export async function invitePath(
  page: Page,
  to: string,
  kind: 'invites' | 'bookings' = 'invites',
) {
  let path = '';
  await expect(async () => {
    const found = await page.request.get(
      `${MAILPIT}/api/v1/search?query=${encodeURIComponent(`to:${to}`)}`,
    );
    const { messages } = (await found.json()) as { messages: { ID: string }[] };
    expect(messages.length).toBeGreaterThan(0);
    const message = await page.request.get(
      `${MAILPIT}/api/v1/message/${messages[0]!.ID}`,
    );
    const { Text } = (await message.json()) as { Text: string };
    const link = new RegExp(`https?://\\S+/${kind}/\\S+`).exec(Text);
    expect(link).not.toBeNull();
    path = new URL(link![0]).pathname;
  }).toPass({ timeout: 20_000 });
  return path;
}

export async function week(page: Page) {
  await page.goto('/');
  await page.getByRole('tab', { name: 'Tuần' }).click();
  await expect(page.locator('[aria-busy="false"]')).toBeVisible();
}

/** Picks a directory entry in an autocomplete field. */
export async function pick(page: Page, field: string, query: string) {
  await page.getByRole('combobox', { name: field }).fill(query);
  await page
    .getByRole('listbox', { name: 'Gợi ý khách mời' })
    .getByRole('option')
    .first()
    .click();
}
