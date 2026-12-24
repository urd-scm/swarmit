<!-- Every moment something was recorded, as marks to go back to. -->
<script lang="ts">
	import { live } from '#lib/live.svelte.ts';
	import { when } from '#lib/words.ts';

	let { moments }: { moments: string[] } = $props();

	let playing = $state(false);
	// One place past the last moment is now.
	const index = $derived(live.at === null ? moments.length : moments.indexOf(live.at));
	const show = (i: number) => live.show(moments[i] ?? null);

	$effect(() => {
		if (!playing) return;
		let stopped = false;
		let timer: ReturnType<typeof setTimeout>;
		const next = async () => {
			if (stopped) return;
			const i = live.at === null ? moments.length : moments.indexOf(live.at);
			if (i >= moments.length) {
				playing = false;
				return;
			}
			await show(i + 1);
			timer = setTimeout(() => void next(), 550);
		};
		timer = setTimeout(() => void next(), 550);
		return () => {
			stopped = true;
			clearTimeout(timer);
		};
	});

	async function play() {
		if (!playing && live.at === null) await show(0);
		playing = !playing;
	}
</script>

<div class={['replay', { past: live.at !== null }]}>
	<button type="button" onclick={() => void play()}>{playing ? 'Pause' : 'Replay'}</button>
	<div class="track" style:--count={moments.length}>
		<svg viewBox="0 0 {moments.length} 1" preserveAspectRatio="none" aria-hidden="true">
			{#each moments as moment, i (moment)}
				<line class={{ gone: i <= index }} x1={i} x2={i} y1="0" y2="1" />
			{/each}
		</svg>
		<input
			type="range"
			min="0"
			max={moments.length}
			value={index}
			aria-label="Moment shown"
			aria-valuetext={live.at === null ? 'Now' : when(live.at)}
			oninput={(event) => {
				playing = false;
				void show(event.currentTarget.valueAsNumber);
			}}
		/>
	</div>
	<output>{live.at === null ? 'Now' : when(live.at)}</output>
	{#if live.at !== null}
		<button
			type="button"
			onclick={() => {
				playing = false;
				void live.show(null);
			}}
		>
			Back to now
		</button>
	{/if}
</div>

<style>
	.replay {
		display: flex;
		align-items: center;
		gap: 1rem;
		padding: 0.5rem 1.25rem;
		background: var(--surface);
	}
	button {
		height: 2.25rem;
		padding: 0 0.9rem;
		border: 1px solid var(--slack);
		border-radius: 8px;
		background: none;
		cursor: pointer;
		white-space: nowrap;
	}
	button:hover {
		border-color: var(--text);
	}
	.track {
		position: relative;
		flex: 1;
		min-width: 4rem;
		height: 2rem;
	}
	/* The thumb's half width at each end, so that a mark lies under the thumb that shows it. */
	svg {
		position: absolute;
		left: 8px;
		width: calc(100% - 16px);
		top: 0.4rem;
		height: 1.2rem;
		overflow: visible;
	}
	line {
		stroke: var(--rule);
		stroke-width: 2;
		vector-effect: non-scaling-stroke;
	}
	.gone {
		stroke: var(--done);
	}
	input {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		margin: 0;
		appearance: none;
		background: none;
		cursor: ew-resize;
	}
	input::-webkit-slider-thumb {
		appearance: none;
		width: 16px;
		height: 1.8rem;
		border: 3px solid var(--surface);
		border-radius: 8px;
		background: var(--text);
	}
	input::-moz-range-thumb {
		box-sizing: border-box;
		width: 16px;
		height: 1.8rem;
		border: 3px solid var(--surface);
		border-radius: 8px;
		background: var(--text);
	}
	output {
		min-width: 7rem;
		font-variant-numeric: tabular-nums;
	}
	.past output {
		font-weight: 700;
	}
	@media (max-width: 40rem) {
		.replay {
			flex-wrap: wrap;
			gap: 0.5rem;
		}
		output {
			min-width: 0;
		}
	}
</style>
