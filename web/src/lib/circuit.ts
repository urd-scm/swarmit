/**
 * Places a project's processes as one circuit. Each process is a row, read from the left.
 * Where a step acts on the world, a line leaves for its target at the right; what the world
 * sends back goes around, and enters at the left of the process it opens.
 */
import { stepsOf } from './words';
import type { Factory, Package, Process, Signal, Step, Target } from './types';

export const SIZES = {
	step: 148,
	left: 300,
	bead: 13,
	token: 24,
	label: 74,
	lane: 16,
	margin: 34,
	target: 200
};

export interface PlacedStep {
	step: Step;
	x: number;
	y: number;
	packages: Package[];
	/** The arc back to where a failure returns, when it is not itself. */
	back: string | null;
}

export interface Row {
	process: Process;
	y: number;
	top: number;
	/** The foot of the lowest flag of its packages, above every arc. */
	flags: number;
	steps: PlacedStep[];
	end: number;
}

export interface Circuit {
	rows: Row[];
	targets: { target: Target; x: number; y: number }[];
	/** From a step to its target. */
	effects: { step: Step; process: string; path: string }[];
	/** From a target around to the process its signal opens, or from nowhere. */
	signals: { signal: Signal; path: string; x: number; y: number; first: boolean }[];
	width: number;
	height: number;
}

type Point = [number, number];

/** A line through points, with its corners rounded. */
export function rounded(points: Point[], radius = 10): string {
	const [first, ...rest] = points;
	if (!first) return '';
	let path = `M${first[0]} ${first[1]}`;
	let last = first;
	rest.forEach((point, i) => {
		const next = rest[i + 1];
		if (!next) {
			path += `L${point[0]} ${point[1]}`;
			return;
		}
		const toward = (to: Point): Point => {
			const length = Math.hypot(to[0] - point[0], to[1] - point[1]);
			const r = length === 0 ? 0 : Math.min(radius, length / 2) / length;
			return [point[0] + (to[0] - point[0]) * r, point[1] + (to[1] - point[1]) * r];
		};
		const [a, b] = [toward(last), toward(next)];
		path += `L${a[0]} ${a[1]}Q${point[0]} ${point[1]} ${b[0]} ${b[1]}`;
		last = point;
	});
	return path;
}

export function circuit(factory: Factory): Circuit {
	const signalsOf = (id: string) => factory.signals.filter((s) => s.opens === id);
	const rows: Row[] = [];
	const effects: Circuit['effects'] = [];
	let y = 0;
	const lanes: { row: Row; at: PlacedStep; laneY: number }[] = [];

	for (const process of factory.processes) {
		const at = process.steps.map((step) =>
			// One that goes on with an older version of it is still at the step of that name.
			factory.packages.filter(
				(p) => p.process === process.id && stepsOf(factory, p)[p.step]?.id === step.id
			)
		);
		const outward = process.steps.filter((s) => s.target !== null);
		const flags = Math.max(0, ...at.map((packages) => packages.length)) * SIZES.token;
		// Deeper when it returns further, so that two arcs never lie on each other.
		const depth = (step: Step, i: number) => {
			const back = process.steps.findIndex((s) => s.id === step.back);
			return back < 0 || back === i ? 0 : 20 + (i - back) * 9;
		};
		const arcs = Math.max(20, ...process.steps.map(depth));
		const entering = signalsOf(process.id).length;
		const top = y;
		const line = y + 62 + flags + 8 + arcs;
		const steps = process.steps.map((step, i): PlacedStep => {
			const x = SIZES.left + 40 + i * SIZES.step;
			const back = process.steps.findIndex((s) => s.id === step.back);
			const toX = SIZES.left + 40 + back * SIZES.step;
			const high = line - depth(step, i);
			return {
				step,
				x,
				y: line,
				packages: at[i] ?? [],
				back:
					back < 0 || back === i
						? null
						: rounded(
								[
									[x - 5, line - SIZES.bead],
									[x - 5, high],
									[toX + 5, high],
									[toX + 5, line - SIZES.bead - 2]
								],
								9
							)
			};
		});
		const row = {
			process,
			y: line,
			top,
			flags: line - arcs - 8,
			steps,
			end: (steps.at(-1)?.x ?? SIZES.left) + 30
		};
		rows.push(row);
		let laneY = line + SIZES.label;
		for (const placed of steps) {
			if (!outward.includes(placed.step)) continue;
			lanes.push({ row, at: placed, laneY });
			laneY += SIZES.lane;
		}
		y = Math.max(laneY, line + entering * 44) + SIZES.margin;
	}

	// Targets, each level with the lines that reach it, none on another.
	const right = Math.max(SIZES.left, ...rows.map((row) => row.end)) + 90;
	const apart = 84;
	let free = 40;
	const targets = factory.targets
		.map((target) => {
			const reaching = lanes.filter((lane) => lane.at.step.target === target.id);
			const sum = reaching.reduce((total, lane) => total + lane.laneY, 0);
			return { target, wants: reaching.length ? sum / reaching.length : 0 };
		})
		.sort((a, b) => a.wants - b.wants)
		.map(({ target, wants }) => {
			const at = Math.max(free, wants);
			free = at + apart;
			return { target, x: right, y: at };
		});
	lanes.forEach(({ row, at, laneY }, i) => {
		const target = targets.find((t) => t.target.id === at.step.target);
		if (!target) return;
		const turn = right - 22 - (i % 6) * 9;
		effects.push({
			step: at.step,
			process: row.process.id,
			path: rounded([
				[at.x, at.y + SIZES.bead],
				[at.x, laneY],
				[turn, laneY],
				[turn, target.y],
				[right - 8, target.y]
			])
		});
	});

	let bottom = Math.max(y, free) + 10;
	const signals = rows.flatMap((row) =>
		signalsOf(row.process.id).map((signal, i): Circuit['signals'][number] => {
			const entry = row.y + i * 44;
			const source = targets.find((t) => t.target.id === signal.from);
			const inner: Point[] =
				i === 0
					? [[SIZES.left + 27, row.y]]
					: [
							[SIZES.left + 6, entry],
							[SIZES.left + 6, row.y + 4]
						];
			// From behind its words, as nothing before them is known.
			const start: Point = [80, entry];
			if (!source)
				return { signal, first: i === 0, x: 60, y: entry, path: rounded([start, ...inner]) };
			const lane = factory.signals.indexOf(signal);
			const outer = right + SIZES.target + 14 + lane * 11;
			const leftmost = 46 - lane * 9;
			const under = bottom;
			bottom += 13;
			return {
				signal,
				first: i === 0,
				x: 60,
				y: entry,
				path: rounded([
					[right + SIZES.target - 10, source.y + 4],
					[outer, source.y + 4],
					[outer, under],
					[leftmost, under],
					[leftmost, entry],
					...inner
				])
			};
		})
	);

	return {
		rows,
		targets,
		effects,
		signals,
		width: right + SIZES.target + 14 + factory.signals.length * 11,
		height: bottom + 10
	};
}
