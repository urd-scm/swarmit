/** What a person's changes to a project's processes write in its files. */
import type { Does, Effect, Factory, Process, Setting, Step } from './types';

/** A step as its form holds it. */
export interface StepDraft {
	title: string;
	about: string;
	does: Does;
	gives: string;
	back: string;
	agent: string;
	changes: boolean;
	minutes: number;
	run: string;
	effect: Effect;
	target: string;
	rollback: string;
	budget: string;
}

/** A name for addresses and files: `Look at it` becomes `look-at-it`. */
export const slug = (title: string) =>
	title
		.toLowerCase()
		.replace(/[^\p{L}\p{N}]+/gu, '-')
		.replace(/^-|-$/g, '');

export const draftOf = (step?: Step): StepDraft => ({
	title: step?.title ?? '',
	about: step?.about ?? '',
	does: step?.does ?? 'agent',
	gives: step?.gives.join(', ') ?? '',
	back: step?.back ?? '',
	agent: step?.agent ?? '',
	changes: step?.changes ?? true,
	minutes: step?.minutes ?? 60,
	run: step?.run ?? '',
	effect: step?.effect ?? 'none',
	target: step?.target ?? '',
	rollback: step?.rollback ?? '',
	budget: step?.budget ?? ''
});

const list = (text: string) => text.split(',').flatMap((word) => word.trim() || []);

/** The keys that differ, and nothing for those that no longer mean anything. */
export function stepSettings(id: string, now: StepDraft, was?: Step, role?: string): Setting[] {
	const before = was ? draftOf(was) : null;
	const agent = now.does === 'agent';
	const command = now.does === 'command';
	const acts = command && now.effect !== 'none';
	const gives = list(now.gives);
	const wanted: Record<string, [now: Setting['value'], was: Setting['value'] | undefined]> = {
		title: [now.title.trim(), before?.title],
		about: [now.about.trim() || null, before?.about || null],
		does: [now.does, before?.does],
		gives: [
			gives.length === 1 ? (gives[0] ?? null) : gives,
			before && list(before.gives).length === 1 ? before.gives : was?.gives
		],
		back: [now.back || null, before?.back || null],
		role: [agent ? (role ?? null) : null, was?.role ?? null],
		agent: [agent ? now.agent || null : null, before?.agent || null],
		changes: [agent && !now.changes ? false : null, before && !before.changes ? false : null],
		minutes: [
			now.does !== 'human' && now.minutes !== 60 ? now.minutes : null,
			before && before.minutes !== 60 ? before.minutes : null
		],
		run: [command ? now.run.trim() : null, was?.run ?? null],
		effect: [acts ? now.effect : null, before && before.effect !== 'none' ? before.effect : null],
		target: [acts ? now.target.trim() || null : null, was?.target ?? null],
		rollback: [
			acts && now.effect === 'reversible' ? now.rollback.trim() : null,
			was?.rollback ?? null
		],
		budget: [acts && now.effect === 'money' ? now.budget.trim() : null, was?.budget ?? null]
	};
	return Object.entries(wanted).flatMap(([key, [value, old]]) =>
		JSON.stringify(value) === JSON.stringify(old ?? null) ? [] : { path: ['step', id, key], value }
	);
}

export const stepsSetting = (process: Process, steps: string[]): Setting => ({
	path: ['process', process.id, 'steps'],
	value: steps
});

/** The steps of a process with one moved by a place. */
export function moved(process: Process, id: string, by: -1 | 1): string[] {
	const steps = process.steps.map((s) => s.id);
	const from = steps.indexOf(id);
	const [one] = steps.splice(from, 1);
	if (one !== undefined) steps.splice(from + by, 0, one);
	return steps;
}

/** The other processes a step is in: a change to it changes them too. */
export const sharedBy = (factory: Factory, process: string, step: string) =>
	factory.processes.filter((p) => p.id !== process && p.steps.some((s) => s.id === step));

/** Every step of the project that a process does not have yet. */
export const otherSteps = (factory: Factory, process: Process): Step[] => [
	...new Map(
		factory.processes
			.flatMap((p) => p.steps)
			.filter((s) => !process.steps.some((own) => own.id === s.id))
			.map((s) => [s.id, s])
	).values()
];
