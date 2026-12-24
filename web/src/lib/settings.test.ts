import { expect, it } from 'vitest';
import { draftOf, moved, slug, stepSettings } from './settings';
import type { Process, Step } from './types';

const step = {
	id: 'deploy',
	title: 'Deploy',
	about: '',
	does: 'command',
	role: null,
	agent: null,
	changes: true,
	minutes: 60,
	run: 'make deploy',
	gives: ['site:up'],
	needs: [],
	back: 'pack',
	effect: 'reversible',
	target: 'site',
	rollback: 'make undo',
	budget: null,
	unattended: null
} as Step;

it('writes only what changed', () => {
	expect(stepSettings('deploy', draftOf(step), step)).toEqual([]);
	expect(stepSettings('deploy', { ...draftOf(step), minutes: 5 }, step)).toEqual([
		{ path: ['step', 'deploy', 'minutes'], value: 5 }
	]);
});

it('takes out what a step of another kind has no use for', () => {
	const written = stepSettings('deploy', { ...draftOf(step), does: 'human' }, step);
	const gone = written.filter((s) => s.value === null).map((s) => s.path[2]);
	expect(gone).toEqual(['run', 'effect', 'target', 'rollback']);
	expect(written).toContainEqual({ path: ['step', 'deploy', 'does'], value: 'human' });
});

it('writes a new step whole, with its role', () => {
	const now = { ...draftOf(), title: 'Read it', gives: 'read, liked', changes: false };
	const written = stepSettings('read-it', now, undefined, 'roles/read-it.md');
	expect(Object.fromEntries(written.map((s) => [s.path[2], s.value]))).toEqual({
		title: 'Read it',
		does: 'agent',
		gives: ['read', 'liked'],
		role: 'roles/read-it.md',
		changes: false
	});
});

it('moves a step and names one', () => {
	const process = { id: 'p', steps: [{ id: 'a' }, { id: 'b' }, { id: 'c' }] } as Process;
	expect(moved(process, 'b', 1)).toEqual(['a', 'c', 'b']);
	expect(moved(process, 'b', -1)).toEqual(['b', 'a', 'c']);
	expect(slug(' Look at it! ')).toBe('look-at-it');
});
