<!-- The steps of a package from top to bottom, and the way it really took through them. -->
<script lang="ts">
	import { trace } from '#lib/trace.ts';
	import type { BeadState, Package, Process } from '#lib/types.ts';
	import Bead from './Bead.svelte';

	let { item, process }: { item: Package; process: Process } = $props();

	const ROW = 46;
	const LEFT = 16;
	const legs = $derived(trace(item, process));
	const failures = $derived(legs.filter((leg) => leg.failed).length);
	// Each return moves the thread aside, so every try keeps its own strand.
	const aside = $derived(Math.min(26, 90 / Math.max(1, failures)));
	const width = $derived(LEFT * 2 + failures * aside);
	const y = (row: number) => ROW / 2 + row * ROW;
	const drawn = $derived.by(() => {
		let x = LEFT;
		return legs.map((leg) => {
			const from = x;
			if (leg.failed) x += aside;
			const middle = (from + x) / 2;
			const path = leg.failed
				? `M${from} ${y(leg.from)}C${middle} ${y(leg.from) + 16} ${x + 6} ${y(leg.from) + 10} ${x} ${y(leg.from) - 14}L${x} ${y(leg.to)}`
				: `M${from} ${y(leg.from)}V${leg.to < process.steps.length ? y(leg.to) : y(leg.from) + ROW / 2}`;
			return { ...leg, path, x: from };
		});
	});
	const now = $derived<number>(LEFT + failures * aside);

	const current = $derived<BeadState>(
		item.status === 'running' || item.status === 'waiting' || item.status === 'ready'
			? item.status
			: 'ahead'
	);
</script>

<div class="trace" style:--row="{ROW}px" style:--width="{width}px">
	<svg {width} height={ROW * process.steps.length} aria-hidden="true">
		{#if item.step < process.steps.length}
			<path class="slack" d="M{now} {y(item.step)}V{y(process.steps.length - 1)}" />
		{/if}
		{#each drawn as leg (leg.at)}
			<path class={leg.failed ? 'failed' : 'passed'} d={leg.path} />
		{/each}
		{#each drawn as leg (leg.at)}
			{#if leg.failed}
				<path class="cross" d="M{leg.x - 5} {y(leg.from) - 5}l10 10m0 -10l-10 10" />
			{:else}
				<Bead
					does={process.steps[leg.from]?.does ?? 'agent'}
					state="passed"
					x={leg.x}
					y={y(leg.from)}
					r={5.5}
				/>
			{/if}
		{/each}
		{#each process.steps as step, i (step.id)}
			{#if i === item.step}
				<Bead does={step.does} state={current} x={now} y={y(i)} r={8} />
			{:else if i > item.step}
				<Bead does={step.does} x={now} y={y(i)} r={5.5} />
			{/if}
		{/each}
	</svg>
	<ol>
		{#each process.steps as step, i (step.id)}
			<li class={{ now: i === item.step }}>
				<span>{step.title}</span>
				<span class="gives">{step.gives.join(', ')}</span>
			</li>
		{/each}
	</ol>
</div>

<style>
	.trace {
		display: grid;
		grid-template-columns: var(--width) 1fr;
		gap: 0.75rem;
	}
	svg {
		overflow: visible;
	}
	path {
		fill: none;
		stroke-linecap: round;
	}
	.slack {
		stroke: var(--slack);
		stroke-width: 2;
	}
	.passed {
		stroke: var(--done);
		stroke-width: 5;
	}
	.failed {
		stroke: var(--slack);
		stroke-width: 2;
		stroke-dasharray: 1 5;
	}
	.cross {
		stroke: var(--text);
		stroke-width: 3;
	}
	ol {
		list-style: none;
	}
	li {
		height: var(--row);
		display: flex;
		flex-direction: column;
		justify-content: center;
		line-height: 1.25;
	}
	.now span:first-child {
		font-weight: 700;
	}
	.gives {
		font-size: 0.8125rem;
		color: var(--muted);
	}
</style>
