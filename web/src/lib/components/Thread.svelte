<!-- A package's thread through its steps: woven up to where it is, slack after. -->
<script lang="ts">
	import type { BeadState, Package, Step } from '#lib/types.ts';
	import Bead from './Bead.svelte';

	let { item, steps, width }: { item: Package; steps: Step[]; width: number } = $props();

	const EDGE = 18;
	const x = (i: number) =>
		steps.length < 2 ? width / 2 : EDGE + (i * (width - 2 * EDGE)) / (steps.length - 1);
	const woven = $derived(item.step >= steps.length ? width : item.step === 0 ? 0 : x(item.step));

	function state(i: number): BeadState {
		if (i < item.step) return 'passed';
		if (i > item.step) return 'ahead';
		return item.status === 'running' || item.status === 'waiting' || item.status === 'ready'
			? item.status
			: 'ahead';
	}
</script>

<svg {width} height="28" viewBox="0 0 {width} 28" aria-hidden="true">
	{#if item.longest}<line class="longest" x1="0" x2={width} y1="14" y2="14" />{/if}
	<line class="slack" x1="0" x2={width} y1="14" y2="14" />
	<path
		class="woven"
		d="M0 14H{width}"
		pathLength="1"
		style:stroke-dashoffset={1 - woven / width}
	/>
	{#each steps as step, i (step.id)}
		<Bead does={step.does} state={state(i)} x={x(i)} y={14} r={i === item.step ? 8 : 5.5} />
	{/each}
</svg>

<style>
	svg {
		display: block;
		overflow: visible;
	}
	.slack {
		stroke: var(--slack);
		stroke-width: 2;
	}
	.longest {
		stroke: var(--text);
		stroke-width: 7;
		opacity: 0.22;
	}
	.woven {
		stroke: var(--done);
		stroke-width: 7;
		stroke-dasharray: 1;
		transition: stroke-dashoffset 0.4s ease-out;
	}
</style>
