<!-- What the runs of a package said, the last one as it speaks. -->
<script lang="ts">
	import { failed, live } from '#lib/live.svelte.ts';
	import type { Line, Package, Process, Run } from '#lib/types.ts';
	import { tick } from 'svelte';

	let { item, process }: { item: Package; process: Process } = $props();

	let runs = $state.raw<Run[]>([]);
	let picked = $state<string | null>(null);
	let said = $state.raw<Line[]>([]);
	let box = $state<HTMLElement>();
	const shown = $derived(picked ?? runs.at(-1)?.id ?? null);
	const title = (run: Run) => process.steps.find((s) => s.id === run.step)?.title ?? run.step;

	$effect(() => {
		const id = item.id;
		// Again after each entry: a run began or ended.
		void item.log.length;
		void live.of<Run[]>(id, 'runs').then((answer) => {
			if (!failed(answer) && id === item.id) runs = answer;
		});
	});

	$effect(() => {
		const [id, run] = [item.id, shown];
		if (run === null) return;
		let gone = false;
		let timer: ReturnType<typeof setTimeout>;
		let all: Line[] = [];
		said = all;
		const more = async () => {
			const answer = await live
				.of<Line[]>(id, `runs/${encodeURIComponent(run)}?from=${all.length}`)
				.catch(() => null);
			if (gone) return;
			if (answer && !failed(answer) && answer.length > 0) {
				// Follows the end, unless the person went up to read.
				const follow = !box || box.scrollHeight - box.scrollTop - box.clientHeight < 80;
				said = all = [...all, ...answer];
				await tick();
				if (follow) box?.scrollTo({ top: box.scrollHeight });
			}
			timer = setTimeout(() => void more(), 1000);
		};
		void more();
		return () => {
			gone = true;
			clearTimeout(timer);
		};
	});
</script>

{#if runs.length === 0}
	<p class="none">Nothing has run yet.</p>
{:else}
	<div class="runs" role="group" aria-label="Runs">
		{#each runs as run (run.id)}
			<button
				aria-pressed={run.id === shown}
				onclick={() => (picked = run.id === runs.at(-1)?.id ? null : run.id)}
			>
				{title(run)}
			</button>
		{/each}
	</div>
	<!-- svelte-ignore a11y_no_noninteractive_tabindex (it scrolls) -->
	<div class="said" bind:this={box} tabindex="0" role="log" aria-label="What was said">
		{#each said as line, i (i)}<p class={line.kind}>{line.text}</p>{/each}
	</div>
{/if}

<style>
	.none {
		color: var(--muted);
	}
	.runs {
		display: flex;
		flex-wrap: wrap;
		gap: 0.4rem;
		margin-bottom: 0.75rem;
	}
	.runs button {
		padding: 0.25rem 0.8rem;
		border: 2px solid transparent;
		border-radius: 99px;
		background: var(--surface);
		cursor: pointer;
	}
	.runs button:hover {
		border-color: var(--slack);
	}
	.runs button[aria-pressed='true'] {
		border-color: var(--text);
	}
	.said {
		flex: 1;
		min-height: 12rem;
		overflow: auto;
		padding: 1rem 1.25rem;
		border-radius: 10px;
		background: var(--surface);
	}
	p {
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.say {
		max-width: 46rem;
		margin: 0.6rem 0;
	}
	.tool,
	.output {
		font:
			0.8125rem/1.55 ui-monospace,
			monospace;
		color: var(--muted);
	}
	.output {
		color: var(--text);
	}
	.note {
		margin: 0.4rem 0;
		font-weight: 700;
	}
</style>
