import { expect, test } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const SITE = 'http://localhost:4698';
const git = (...words: string[]) =>
	execFileSync('git', ['-C', 'test-results/work', ...words], { encoding: 'utf8' }).trim();

test('a package goes from words to the base branch', { tag: '@writes' }, async ({ page }) => {
	// Without the key one can look, and nothing more.
	await page.goto(`${SITE}/work`);
	await expect(page.getByText('Not working')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Start work' })).toHaveCount(0);
	await page.goto(`${SITE}/key/${process.env['SWARMIT_KEY'] ?? ''}`);
	await page
		.getByRole('link', { name: /Greeter/ })
		.first()
		.click();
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

test(
	'a project is started, planned and closed from the page',
	{ tag: '@writes' },
	async ({ page }) => {
		await page.goto(`${SITE}/key/${process.env['SWARMIT_KEY'] ?? ''}`);
		await page.getByRole('link', { name: 'Start a project' }).click();
		const folder = resolve('test-results/made/shop');
		await page.getByLabel('Name', { exact: true }).fill('My shop');
		await page.getByRole('combobox', { name: /^Folder/ }).fill(resolve('test-results/wo'));
		await expect(page.locator('datalist option')).toHaveCount(1);
		await page.getByRole('combobox', { name: /^Folder/ }).fill(folder);
		await page.getByRole('radio', { name: /product/ }).check();
		await page.getByRole('button', { name: 'Start it' }).click();
		await expect(page).toHaveURL(`${SITE}/shop`);

		// Its first package is paused until someone writes a plan.
		await page.goto(`${SITE}/shop/package/first-change`);
		await page.getByRole('link', { name: 'Change this package' }).click();
		await page.getByLabel('Title').fill('Sell a cup');
		await page.getByLabel('Plan').fill('One page with one cup and its price.');
		await page.getByLabel('Paths it may change').fill('site/**');
		await page.getByRole('button', { name: 'Save the package' }).click();
		await expect(page.getByRole('heading', { name: 'Sell a cup' })).toBeVisible();
		await expect(page.getByText('site/**')).toBeVisible();
		await page.getByRole('button', { name: 'Go on' }).click();
		await expect(page.getByText('Nothing keeps it from starting')).toBeVisible();

		await page.getByRole('link', { name: 'Projects' }).click();
		const shop = page.getByRole('link', { name: /My shop.*1 ready/ });
		await expect(shop).toBeVisible();
		await page.getByRole('button', { name: 'Close My shop' }).click();
		await expect(shop).toHaveCount(0);
		expect(existsSync(`${folder}/factory.toml`)).toBe(true);
		await page.getByRole('link', { name: 'Open a folder' }).click();
		await page.getByRole('combobox', { name: /^Folder/ }).fill(folder);
		await page.getByRole('button', { name: 'Open it' }).click();
		await expect(page.getByLabel('Project', { exact: true })).toHaveValue('shop');
	}
);

test('a process is changed where it is drawn', { tag: '@writes' }, async ({ page }) => {
	const file = 'test-results/shaped/factory.toml';
	await page.goto(`${SITE}/key/${process.env['SWARMIT_KEY'] ?? ''}`);
	await page.goto(`${SITE}/shaped/processes`);
	await page.getByRole('link', { name: 'Add a step to change' }).click();
	const panel = page.getByRole('complementary');
	await panel.getByLabel('Name').fill('Read it again');
	await panel.getByLabel('Its instructions').fill('Look for what is wrong.');
	await panel.getByRole('checkbox', { name: /may change files/ }).uncheck();
	await panel.getByLabel('What proves it is done').fill('review:passed');
	await panel.getByRole('button', { name: 'Add the step' }).click();
	const steps = page.locator('.step .name');
	await expect(steps).toHaveText(['Build', 'Approve', 'Land', 'Read it again']);
	await panel.getByRole('button', { name: 'Earlier' }).click();
	await panel.getByRole('button', { name: 'Earlier' }).click();
	await expect(steps).toHaveText(['Build', 'Read it again', 'Approve', 'Land']);
	expect(readFileSync('test-results/shaped/roles/read-it-again.md', 'utf8')).toContain('wrong');

	// What would break the project is refused, with the reason.
	await page.getByRole('link', { name: 'Build change:written' }).press('Enter');
	const before = readFileSync(file, 'utf8');
	await panel.getByRole('button', { name: 'Take it out' }).click();
	await expect(panel.getByRole('alert')).toContainText('not before it');
	expect(readFileSync(file, 'utf8')).toBe(before);

	await page.getByRole('link', { name: 'Settings' }).click();
	await page.getByLabel('Steps at once').fill('4');
	await page.getByRole('button', { name: 'Save the settings' }).click();
	await expect(page.getByRole('status').filter({ hasText: 'Saved.' })).toBeVisible();
	await expect(page.getByLabel('Its text')).toHaveValue(/workers = 4/);
	await page.getByLabel('Its text').fill('[project');
	await page.getByRole('button', { name: 'Save the file' }).click();
	await expect(page.getByRole('alert')).toContainText('Nothing was changed');
	expect(readFileSync(file, 'utf8')).toContain('workers = 4');
});
