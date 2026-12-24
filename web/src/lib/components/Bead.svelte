<!--
	A step on a thread. Its shape says who does it: a circle for an agent, a square for a
	command, a diamond for a person. Its fill says whether the thread has passed it.
-->
<script lang="ts">
	import type { BeadState, Does } from '#lib/types.ts';

	let {
		does,
		state = 'ahead',
		x = 0,
		y = 0,
		r = 7
	}: { does: Does; state?: BeadState; x?: number; y?: number; r?: number } = $props();
</script>

<g class={state} transform="translate({x} {y})">
	{#if state === 'running'}<circle class="pulse" r={r * 1.2} />{/if}
	{#if does === 'human'}
		<path class="shape" d="M0 {-r * 1.25}L{r * 1.25} 0L0 {r * 1.25}L{-r * 1.25} 0Z" />
	{:else if does === 'command'}
		<rect class="shape" x={-r * 0.95} y={-r * 0.95} width={r * 1.9} height={r * 1.9} rx="1.5" />
	{:else}
		<circle class="shape" {r} />
	{/if}
</g>

<style>
	.shape {
		fill: var(--ground);
		stroke: var(--slack);
		stroke-width: 2.5;
		transition:
			fill 0.3s,
			stroke 0.3s;
	}
	.passed .shape {
		fill: var(--done);
		stroke: var(--done);
	}
	.running .shape {
		fill: var(--busy);
		stroke: var(--busy);
	}
	.waiting .shape {
		fill: var(--you);
		stroke: var(--you);
	}
	.ready .shape {
		stroke: var(--text);
		stroke-width: 3;
	}
	.pulse {
		fill: none;
		stroke: var(--busy);
		stroke-width: 2;
		transform-box: fill-box;
		transform-origin: center;
		animation: pulse 2.4s ease-out infinite;
	}
	@keyframes pulse {
		from {
			opacity: 0.9;
		}
		to {
			opacity: 0;
			transform: scale(2.1);
		}
	}
</style>
