import { describe, expect, it } from 'vitest';
import { family, place, settle, type Item } from './graph';

const sizes = { node: 100, gap: 40, row: 50, lane: 10 };
const items = (text: string): Item[] =>
	text.split(' ').map((one) => {
		const [id = '', needs] = one.split(':');
		return { id, needs: needs ? needs.split(',') : [] };
	});
const at = (graph: ReturnType<typeof place>, id: string) => {
	const node = graph.nodes.find((n) => n.id === id);
	if (!node) throw new Error(id);
	return node;
};

describe('place', () => {
	it('puts each node after what it needs, and never one on another', () => {
		const given = items('a b c:a d:a,b e:c,d f:a g h:f,e i:a');
		const graph = place(given, sizes);
		for (const item of given) {
			for (const need of item.needs) {
				expect(at(graph, need).x).toBeLessThan(at(graph, item.id).x);
			}
		}
		for (const a of graph.nodes) {
			for (const b of graph.nodes) {
				if (a.id < b.id && a.x === b.x) expect(Math.abs(a.y - b.y)).toBeGreaterThan(49.9);
			}
			expect(a.y).toBeGreaterThanOrEqual(24.9);
			expect(a.y + 25).toBeLessThanOrEqual(graph.height + 0.1);
			expect(a.x + 100).toBeLessThanOrEqual(graph.width);
		}
		expect(graph.threads).toHaveLength(9);
	});

	it('draws a single chain straight', () => {
		const graph = place(items('a b:a c:b'), sizes);
		expect(new Set(graph.nodes.map((n) => n.y)).size).toBe(1);
	});

	it('gives the same picture for the same files', () => {
		const given = items('a b:a c:a d:b,c');
		expect(place(given, sizes)).toEqual(place(given, sizes));
	});

	it('still draws what is wrong: a circle, itself, a name that does not exist', () => {
		const graph = place(items('a:b b:a c:c,gone'), sizes);
		expect(graph.nodes).toHaveLength(3);
		expect(graph.threads).toHaveLength(1);
		expect(place([], sizes).nodes).toEqual([]);
	});
});

it('settles cells in order, apart, and where they want to be when they can', () => {
	expect(settle([10, 100], [20, 20])).toEqual([10, 100]);
	expect(settle([50, 50], [20, 20])).toEqual([40, 60]);
	expect(settle([90, 10, 200], [20, 20, 20])).toEqual([40, 60, 200]);
});

it('finds the whole family of a package, and not its cousins', () => {
	const given = items('a b:a c:b d:a e');
	expect([...family(given, 'b')].sort()).toEqual(['a', 'b', 'c']);
	expect([...family(items('a:b b:a'), 'a')].sort()).toEqual(['a', 'b']);
});
