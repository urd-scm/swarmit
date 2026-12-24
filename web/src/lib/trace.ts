/**
 * The way a package really went: down one row for each step passed, back up when one failed.
 */
import type { Package, Process } from './types';

export interface Leg {
	from: number;
	to: number;
	/** The index of what happened, from the left. */
	at: number;
	failed: boolean;
	note: string | null;
}

export function trace(item: Package, process: Process): Leg[] {
	const legs: Leg[] = [];
	let row = 0;
	for (const entry of item.log) {
		if (entry.result === 'started') continue;
		const step = process.steps[row];
		// A log that doesn't follow its process is a problem told elsewhere.
		if (step?.id !== entry.step) break;
		const failed = entry.result === 'failed';
		const to = failed ? process.steps.findIndex((s) => s.id === step.back) : row + 1;
		legs.push({ from: row, to, at: legs.length, failed, note: entry.note });
		row = to;
	}
	return legs;
}
