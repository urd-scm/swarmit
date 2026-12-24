import { expect, test } from '@playwright/test';
import { execFileSync } from 'node:child_process';

const SITE = 'http://localhost:4698';
const git = (...words: string[]) =>
	execFileSync('git', ['-C', 'test-results/work', ...words], { encoding: 'utf8' }).trim();

test('a package goes from words to the base branch', { tag: '@writes' }, async ({ page }) => {
	// Without the key one can look, and nothing more.
	await page.goto(SITE);
	await expect(page.getByText('Not working')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Start work' })).toHaveCount(0);
	await page.goto(`${SITE}/key/${process.env['SWARMIT_KEY'] ?? ''}`);
	await expect(page).toHaveURL(`${SITE}/work`);

	await page.getByRole('link', { name: 'Write the first one.' }).click();
	await page.getByLabel('Title').fill('Greet people');
	await page.getByLabel('Plan').fill('Say it nicely.');
	await page.getByLabel('Paths it may change').fill('greeting.txt');
	await page.getByRole('button', { name: 'Write the package' }).click();
	await expect(page).toHaveURL(/package=greet-people/);
	await page.getByRole('button', { name: 'Start work' }).click();

	await page.getByRole('link', { name: 'See its change and its runs' }).click();
	await expect(page.getByText('The greeting is hello.').first()).toBeVisible();
	await expect(page.locator('tr.added')).toHaveText(/hello/);
	await page.getByRole('button', { name: 'Runs' }).click();
	await expect(page.getByRole('log')).toContainText('I will write hello.');

	// Sent back, with a reason: no reason, no way back.
	const back = page.getByRole('button', { name: 'Send back to "Build"' });
	await expect(back).toBeDisabled();
	await page.getByLabel('What to change or remember').fill('Say goodbye');
	await back.click();
	await page.getByRole('button', { name: 'Change, 1 file' }).click();
	await expect(page.locator('tr.added')).toHaveText(/goodbye/);
	expect(git('log', '--format=%s', 'main')).toBe('Start');

	await page.getByRole('button', { name: 'Approve' }).click();
	await expect(page.getByText('Every step passed.')).toBeVisible();
	expect(git('log', '-1', '--format=%s', 'main')).toBe('Greet people');
	expect(git('show', 'main:greeting.txt')).toBe('goodbye');
	expect(git('branch', '--list', 'swarmit/*')).toBe('');
	// What landed can still be read.
	await expect(page.locator('tr.added')).toHaveText(/goodbye/);
});
