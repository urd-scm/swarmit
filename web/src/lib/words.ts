import type { BeadState, Factory, Package, Process, Status, Step } from './types';

/** The states, in the order a person cares about them. */
export const STATES: { status: Status; label: string }[] = [
	{ status: 'waiting', label: 'wait for you' },
	{ status: 'stuck', label: 'stuck' },
	{ status: 'running', label: 'in progress' },
	{ status: 'ready', label: 'ready' },
	{ status: 'held', label: 'held back' },
	{ status: 'blocked', label: 'blocked' },
	{ status: 'paused', label: 'paused' },
	{ status: 'done', label: 'done' }
];

/** The process a package follows: the one it began, or today's. */
export function processOf(factory: Factory, item: Package): Process | undefined {
	return item.began ?? factory.processes.find((p) => p.id === item.process);
}

export const stepsOf = (factory: Factory, item: Package): Step[] =>
	processOf(factory, item)?.steps ?? [];

/** How the step a package is at is drawn. What is stuck waits for you too. */
export function beadOf(item: Package): BeadState {
	switch (item.status) {
		case 'running':
		case 'waiting':
		case 'ready':
			return item.status;
		case 'stuck':
			return 'waiting';
		default:
			return 'ahead';
	}
}

/** One line on where a package is. */
export function standing(factory: Factory, item: Package): string {
	const step = stepsOf(factory, item)[item.step]?.title ?? '';
	const name = (id: string | undefined) => factory.packages.find((p) => p.id === id)?.title ?? id;
	const more = item.blockers.length > 1 ? ` and ${item.blockers.length - 1} more` : '';
	switch (item.status) {
		case 'done':
			return 'Done';
		case 'running': {
			const by = item.log.at(-1)?.by;
			return by ? `${step}, by ${by}` : step;
		}
		case 'waiting':
			return `You: ${step}`;
		case 'stuck':
			return `Stuck: ${step}`;
		case 'ready':
			return `Ready: ${step}`;
		case 'blocked':
			return `After ${name(item.blockers[0])}${more}`;
		case 'held':
			return `Held back by ${name(item.blockers[0])}${more}`;
		case 'paused':
			return 'Paused';
	}
}

const FORMAT = new Intl.DateTimeFormat('en-GB', {
	day: 'numeric',
	month: 'short',
	hour: '2-digit',
	minute: '2-digit'
});

export const when = (at: string) => FORMAT.format(new Date(at));
