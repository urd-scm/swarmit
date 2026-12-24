import { expect, test, type Page } from '@playwright/test';
import { readFile, writeFile } from 'node:fs/promises';

// Not by its words: a package also names those it waits for.
const node = (page: Page, id: string) => page.locator(`a.node[href="?package=${id}"]`);

const FOLDER = 'test-results/factories';

test('the first page lists the projects, and each leads to its map', async ({ page }) => {
	await page.goto('/');
	await expect(page.getByRole('link', { name: /Cairn.*1 waits for you/ })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Start a project' })).toHaveCount(0);
	await page.getByRole('link', { name: /Tidelog/ }).click();
	await expect(page).toHaveURL(/\/tidelog$/);
	await expect(node(page, 'subscription')).toBeVisible();
	await page.getByLabel('Project').selectOption('Cairn');
	await expect(node(page, 'journal')).toBeVisible();
});

test('a package says why it is where it is, and shows the way it took', async ({ page }) => {
	await page.goto('/tidelog');
	await node(page, 'subscription').click();
	const panel = page.getByRole('complementary');
	await expect(panel).toContainText('it touches billing/**');
	await expect(panel).toContainText('a refund leaves the subscription on');
	await expect(panel.locator('.cross')).toHaveCount(1);
	// Its family stays lit, the rest steps back.
	await expect(node(page, 'version-1')).not.toHaveClass(/dim/);
	await expect(node(page, 'forecast')).toHaveClass(/dim/);
	await panel.getByRole('link', { name: 'Close' }).click();
	await expect(panel).toHaveCount(0);
});

test('a drag moves the map and opens nothing', async ({ page }) => {
	await page.goto('/tidelog');
	const accounts = node(page, 'accounts');
	const before = await accounts.locator('.title').boundingBox();
	if (!before) throw new Error('not drawn');
	await page.mouse.move(before.x + 10, before.y + 5);
	await page.mouse.down();
	await page.mouse.move(before.x + 90, before.y + 45, { steps: 5 });
	await page.mouse.up();
	const after = await accounts.locator('.title').boundingBox();
	expect(after?.x).toBeCloseTo(before.x + 80, 0);
	await expect(page).toHaveURL(/\/tidelog$/);
	await accounts.click();
	await expect(page).toHaveURL(/package=accounts/);
});

test('the states filter the map', async ({ page }) => {
	await page.goto('/tidelog');
	await page.getByRole('button', { name: '2 wait for you' }).click();
	await expect(page.locator('.node:not(.dim)')).toHaveCount(2);
});

test('the past can be replayed, and left', async ({ page }) => {
	await page.goto('/tidelog');
	const journal = node(page, 'journal');
	await expect(journal).toContainText('Done');
	await page.getByLabel('Moment shown').fill('0');
	await expect(journal).toContainText('Build, by atlas');
	await page.getByRole('button', { name: 'Replay' }).click();
	await expect(page.getByLabel('Moment shown')).toHaveValue('2');
	await page.getByRole('button', { name: 'Pause' }).click();
	await page.getByRole('button', { name: 'Back to now' }).click();
	await expect(journal).toContainText('Done');
});

test('the processes show what they change outside, and what comes back', async ({ page }) => {
	await page.goto('/tidelog/processes');
	await expect(page.getByRole('heading', { name: 'promote' })).toBeVisible();
	await page.getByRole('button', { name: 'store' }).press('Enter');
	await expect(page.locator('.effect:not(.dim)')).toHaveCount(1);
	await expect(page.locator('path.signal:not(.dim)')).toHaveCount(2);
	await page.getByRole('link', { name: 'Buy ads' }).press('Enter');
	const panel = page.getByRole('complementary');
	await expect(panel).toContainText('At most 80 EUR');
	await expect(panel).toContainText('budget:approved');
});

test('the page follows the files', { tag: '@writes' }, async ({ page }) => {
	await page.goto('/live');
	const swaps = node(page, 'swaps');
	await expect(swaps).toContainText('Ready: Build');
	const file = `${FOLDER}/live/packages/swaps.md`;
	const text = await readFile(file, 'utf8');
	const log =
		'log = [{ at = 2026-12-24T08:00:00Z, step = "build", result = "started", by = "ada" }]';
	await writeFile(file, text.replace('touches', `${log}\ntouches`));
	await expect(swaps).toContainText('Build, by ada');
});

test(
	'a mistake in the files is told, and gone once fixed',
	{ tag: '@writes' },
	async ({ page }) => {
		await page.goto('/broken');
		const file = `${FOLDER}/broken/factory.toml`;
		const text = await readFile(file, 'utf8');
		await writeFile(file, text.replace('gives = "units:pass"\n', ''));
		await page.getByText('1 mistake to fix in the files').click();
		await expect(page.getByText('ends on nothing')).toBeVisible();
		await writeFile(file, text.replace('[project]', '[project'));
		await expect(page.getByRole('alert')).toContainText('factory.toml');
		await writeFile(file, text);
		await expect(page.getByRole('alert')).toHaveCount(0);
		await expect(page.getByText('to fix in the files')).toHaveCount(0);
	}
);
