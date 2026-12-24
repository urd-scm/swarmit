import { expect, it } from 'vitest';
import { circuit, rounded } from './circuit';
import type { Factory } from './types';

const step = (id: string, back = id, target: string | null = null) => ({ id, back, target });
const factory = {
	processes: [
		{ id: 'make', steps: [step('build'), step('check', 'build')] },
		{ id: 'ship', steps: [step('pack'), step('send', 'pack', 'shop')] }
	],
	targets: [{ id: 'shop' }, { id: 'unused' }],
	signals: [
		{ id: 'review', from: 'shop', opens: 'make' },
		{ id: 'idea', from: null, opens: 'make' }
	],
	packages: [
		{ id: 'a', process: 'make', step: 1 },
		{ id: 'b', process: 'make', step: 2 }
	]
} as unknown as Factory;

it('draws every process, target, effect and signal once, inside the picture', () => {
	const drawn = circuit(factory);
	expect(drawn.rows.map((r) => r.process.id)).toEqual(['make', 'ship']);
	expect(drawn.targets).toHaveLength(2);
	expect(drawn.effects.map((e) => e.step.id)).toEqual(['send']);
	expect(drawn.signals).toHaveLength(2);
	for (const path of [...drawn.effects, ...drawn.signals].map((l) => l.path)) {
		const numbers = path.match(/-?[\d.]+/g)?.map(Number) ?? [];
		const xs = numbers.filter((_, i) => i % 2 === 0);
		const ys = numbers.filter((_, i) => i % 2 === 1);
		expect(Math.min(...xs)).toBeGreaterThanOrEqual(0);
		expect(Math.max(...xs)).toBeLessThanOrEqual(drawn.width);
		expect(Math.max(...ys)).toBeLessThanOrEqual(drawn.height);
	}
});

it('puts a package at its step, and one that is done nowhere', () => {
	const [make] = circuit(factory).rows;
	expect(make?.steps.map((s) => s.packages.map((p) => p.id))).toEqual([[], ['a']]);
	expect(make?.steps.map((s) => s.back !== null)).toEqual([false, true]);
});

it('rounds corners without passing the points', () => {
	expect(
		rounded(
			[
				[0, 0],
				[10, 0],
				[10, 10]
			],
			4
		)
	).toBe('M0 0L6 0Q10 0 10 4L10 10');
	expect(
		rounded([
			[0, 0],
			[0, 0],
			[5, 0]
		])
	).not.toContain('NaN');
});
