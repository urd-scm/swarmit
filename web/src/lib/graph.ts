/**
 * Places a graph from left to right: each node in a column after everything it needs, in an
 * order that crosses few threads, level with its neighbours where there is room.
 */

export interface Item {
	id: string;
	needs: string[];
}

export interface Placed {
	id: string;
	x: number;
	y: number;
}

export interface Thread {
	from: string;
	to: string;
	path: string;
}

export interface Graph {
	nodes: Placed[];
	threads: Thread[];
	width: number;
	height: number;
}

export interface Sizes {
	/** The width of a node, and the room for threads between two columns. */
	node: number;
	gap: number;
	/** The height of a node with its margin, and of a thread passing beside nodes. */
	row: number;
	lane: number;
}

/** A node, or one column of a thread that passes over it. */
interface Cell {
	key: string;
	real: boolean;
	column: number;
	y: number;
	before: Cell[];
	after: Cell[];
}

/** The needs that can be drawn forward: known ones, less those that close a circle. */
function forward(items: Item[]): Map<string, string[]> {
	const known = new Map(items.map((item) => [item.id, item]));
	const kept = new Map<string, string[]>();
	const open = new Set<string>();
	const visit = (item: Item) => {
		if (kept.has(item.id) || open.has(item.id)) return;
		open.add(item.id);
		const needs: string[] = [];
		for (const id of new Set(item.needs)) {
			const need = known.get(id);
			if (!need || open.has(id)) continue;
			visit(need);
			needs.push(id);
		}
		open.delete(item.id);
		kept.set(item.id, needs);
	};
	items.forEach(visit);
	return kept;
}

function columns(needs: Map<string, string[]>): Map<string, number> {
	const column = new Map<string, number>();
	// `needs` holds each item after what it needs.
	for (const [id, before] of needs) {
		column.set(id, Math.max(-1, ...before.map((n) => column.get(n) ?? 0)) + 1);
	}
	// What needs nothing stands just before the first that needs it, not far at the left.
	for (const [id, before] of needs) {
		if (before.length > 0) continue;
		const users = [...needs].filter(([, n]) => n.includes(id)).map(([user]) => user);
		if (users.length > 0) {
			column.set(id, Math.min(...users.map((user) => column.get(user) ?? 1)) - 1);
		}
	}
	return column;
}

const mean = (cells: Cell[]) => cells.reduce((sum, cell) => sum + cell.y, 0) / cells.length;

/** Puts cells as near as can be to where they want to be, in their order, none too close. */
export function settle(wanted: number[], sizes: number[]): number[] {
	// Taking the sizes away leaves only an order to keep; neighbours that would cross share
	// the mean of what they want.
	let offset = 0;
	const offsets = sizes.map((size) => {
		const middle = offset + size / 2;
		offset += size;
		return middle;
	});
	const blocks: { sum: number; count: number }[] = [];
	wanted.forEach((y, i) => {
		let block = { sum: y - (offsets[i] ?? 0), count: 1 };
		for (;;) {
			const last = blocks.at(-1);
			if (!last || last.sum / last.count <= block.sum / block.count) break;
			blocks.pop();
			block = { sum: last.sum + block.sum, count: last.count + block.count };
		}
		blocks.push(block);
	});
	return blocks
		.flatMap((block) => Array<number>(block.count).fill(block.sum / block.count))
		.map((y, i) => y + (offsets[i] ?? 0));
}

export function place(items: Item[], sizes: Sizes): Graph {
	const needs = forward(items);
	const column = columns(needs);
	const count = Math.max(0, ...column.values()) + 1;
	const grid: Cell[][] = Array.from({ length: count }, () => []);
	const add = (key: string, real: boolean, at: number): Cell => {
		const cell: Cell = { key, real, column: at, y: 0, before: [], after: [] };
		grid[at]?.push(cell);
		return cell;
	};
	const join = (a: Cell, b: Cell) => {
		a.after.push(b);
		b.before.push(a);
	};

	const cells = new Map(items.map((i) => [i.id, add(i.id, true, column.get(i.id) ?? 0)]));
	const routes: { from: Cell; to: Cell; via: Cell[] }[] = [];
	for (const [id, before] of needs) {
		for (const need of before) {
			const [from, to] = [cells.get(need), cells.get(id)];
			if (!from || !to) continue;
			const via: Cell[] = [];
			for (let at = from.column + 1; at < to.column; at++) {
				via.push(add(`${need} ${id} ${at}`, false, at));
			}
			[from, ...via, to].reduce((a, b) => (join(a, b), b));
			routes.push({ from, to, via });
		}
	}

	// Sweep forth and back, each time ordering a column by where its neighbours are.
	const size = (cell: Cell) => (cell.real ? sizes.row : sizes.lane);
	const arrange = (cells: Cell[], beside: (cell: Cell) => Cell[]) => {
		const wants = new Map(cells.map((c) => [c, beside(c).length ? mean(beside(c)) : c.y]));
		const want = (cell: Cell) => wants.get(cell) ?? 0;
		cells.sort((a, b) => want(a) - want(b));
		const y = settle(cells.map(want), cells.map(size));
		cells.forEach((cell, i) => (cell.y = y[i] ?? 0));
	};
	for (const cells of grid) arrange(cells, () => []);
	for (let sweep = 0; sweep < 12; sweep++) {
		for (const cells of grid) arrange(cells, (cell) => cell.before);
		for (const cells of [...grid].reverse()) arrange(cells, (cell) => cell.after);
	}
	for (const cells of grid) arrange(cells, (cell) => [...cell.before, ...cell.after]);

	const all = grid.flat();
	const top = Math.min(0, ...all.map((cell) => cell.y - size(cell) / 2));
	for (const cell of all) cell.y -= top;
	const left = (cell: Cell) => cell.column * (sizes.node + sizes.gap);

	return {
		nodes: [...cells.values()].map((cell) => ({ id: cell.key, x: left(cell), y: cell.y })),
		threads: routes.map(({ from, to, via }) => {
			let path = `M${left(from) + sizes.node} ${round(from.y)}`;
			let [x, y] = [left(from) + sizes.node, from.y];
			for (const cell of [...via, to]) {
				path += curve(x, y, left(cell), cell.y);
				[x, y] = [left(cell), cell.y];
				if (!cell.real) {
					x += sizes.node;
					path += `H${x}`;
				}
			}
			return { from: from.key, to: to.key, path };
		}),
		width: count * (sizes.node + sizes.gap) - sizes.gap,
		height: Math.max(sizes.row, ...all.map((cell) => cell.y + size(cell) / 2))
	};
}

const round = (n: number) => Math.round(n * 10) / 10;

function curve(x: number, y: number, toX: number, toY: number): string {
	const middle = (x + toX) / 2;
	return `C${middle} ${round(y)} ${middle} ${round(toY)} ${toX} ${round(toY)}`;
}

/** Everything a package needs and everything that needs it, however far, and itself. */
export function family(items: Item[], id: string): Set<string> {
	const found = new Set([id]);
	const walk = (start: string, next: (id: string) => string[]) => {
		const seen = new Set([start]);
		for (const at of seen) for (const n of next(at)) seen.add(n);
		for (const n of seen) found.add(n);
	};
	walk(id, (at) => items.find((item) => item.id === at)?.needs ?? []);
	walk(id, (at) => items.filter((item) => item.needs.includes(at)).map((item) => item.id));
	return found;
}
