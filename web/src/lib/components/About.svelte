<!-- A package in words: why it is where it is, the way it took, its plan and its history. -->
<script lang="ts">
	import { page } from '$app/state';
	import { live } from '#lib/live.svelte.ts';
	import type { Package, Process } from '#lib/types.ts';
	import { when } from '#lib/words.ts';
	import Trace from './Trace.svelte';

	let { item, process }: { item: Package; process: Process } = $props();
	const edit = $derived(
		`/${encodeURIComponent(page.params['factory'] ?? '')}/package/${encodeURIComponent(item.id)}/edit`
	);
	const RESULTS = {
		started: 'started',
		passed: 'passed',
		failed: 'failed',
		stopped: 'stopped',
		retried: 'to try again',
		paused: 'paused',
		resumed: 'resumed'
	};
</script>

<div class="explain">
	{#each item.explain as line, i (i)}<p>{line}</p>{/each}
</div>
<Trace {item} {process} />
{#if item.body}
	<h3>Plan</h3>
	<p class="body">{item.body}</p>
{/if}
{#if item.touches.length > 0}
	<h3>May change</h3>
	<ul class="paths">
		{#each item.touches as path (path)}<li>{path}</li>{/each}
	</ul>
{/if}
{#if live.work?.may_act && item.status !== 'done' && item.status !== 'running'}
	<p class="edit"><a class="button" href={edit}>Change this package</a></p>
{/if}
{#if item.log.length > 0}
	<h3>History</h3>
	<ol class="log">
		{#each [...item.log].reverse() as entry, i (i)}
			<li>
				<time datetime={entry.at}>{when(entry.at)}</time>
				<span>
					{process.steps.find((s) => s.id === entry.step)?.title ?? entry.step}
					{RESULTS[entry.result]}{entry.by ? `, by ${entry.by}` : ''}{#if entry.note}<em>
							{entry.note}
						</em>{/if}
				</span>
			</li>
		{/each}
	</ol>
{/if}

<style>
	.explain {
		margin-bottom: 1rem;
	}
	.explain p + p {
		margin-top: 0.35rem;
	}
	h3 {
		margin: 1.5rem 0 0.35rem;
		font-size: 1rem;
	}
	.edit {
		margin-top: 1rem;
	}
	.body {
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.paths,
	.log {
		list-style: none;
	}
	.paths li {
		overflow-wrap: anywhere;
	}
	.log li {
		display: grid;
		grid-template-columns: 7rem minmax(0, 1fr);
		gap: 0.5rem;
		padding: 0.25rem 0;
		font-size: 0.9375rem;
	}
	time {
		color: var(--muted);
		font-variant-numeric: tabular-nums;
	}
	em {
		display: block;
		max-height: 12rem;
		overflow: auto;
		color: var(--muted);
		font-style: normal;
		white-space: pre-line;
		overflow-wrap: anywhere;
	}
</style>
