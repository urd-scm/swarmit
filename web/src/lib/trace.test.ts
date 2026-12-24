import { expect, it } from 'vitest';
import { trace } from './trace';
import type { Package, Process } from './types';

const process = {
	steps: [
		{ id: 'build', back: 'build' },
		{ id: 'check', back: 'build' },
		{ id: 'approve', back: 'build' }
	]
} as Process;
const item = (log: string) =>
	({
		log: log.split(' ').map((one) => {
			const [step, result] = one.split(':');
			return { step, result, note: null };
		})
	}) as Package;

it('goes down when a step passes and back up when it fails', () => {
	const legs = trace(
		item('build:started build:passed check:failed build:passed check:passed'),
		process
	);
	expect(legs.map((l) => [l.from, l.to])).toEqual([
		[0, 1],
		[1, 0],
		[0, 1],
		[1, 2]
	]);
	expect(legs.map((l) => l.failed)).toEqual([false, true, false, false]);
});

it('stops where a log no longer follows its process', () => {
	expect(trace(item('build:passed approve:passed'), process)).toHaveLength(1);
});
